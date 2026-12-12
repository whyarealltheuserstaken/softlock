//! Dev-launch session. The window thread owns the lock controller. The hook
//! thread only stores events.

use std::panic::AssertUnwindSafe;
#[cfg(feature = "simulated-physical")]
use std::sync::atomic::AtomicIsize;
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicPtr, AtomicU8, AtomicU32, AtomicU64, Ordering,
};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use softlock_core::{
    DisplayMode, Event, FailReason, GuardHealth, HEARTBEAT_INTERVAL, HeartbeatReport, LaunchNonce,
    LockController, LockScreenLook, LockSource, LockState, MethodId, Overlay, OverlayHealth,
    PinAuthority, PinDecision, Secret,
};
use zeroize::Zeroize;

use super::failclosed;
use super::guard;
use super::overlay;
use super::platform::WinPlatform;
use super::queue::{EventQueue, KIND_CLICK, KIND_KEY, KIND_WHEEL, RawEvent};
use crate::real_lock::RealLock;

/// How long to wait before asking Windows to lock again after both calls failed.
const OS_LOCK_RETRY: Duration = Duration::from_secs(1);

/// Colour the overlay fills with. Captures must not contain it.
pub const OVERLAY_MARKER: (u8, u8, u8) = (1, 255, 2);

pub(crate) static SESSION: AtomicPtr<Shared> = AtomicPtr::new(std::ptr::null_mut());

const PIN_CHAR_LIMIT: u32 = 128;
const PASSWORD_CHAR_LIMIT: u32 = 127;
const METHOD_PIN: u8 = 0;
const METHOD_PASSWORD: u8 = 1;
pub(crate) const METHOD_HELLO: u8 = 2;

pub struct DevConfig {
    /// Decides a PIN. The host does not hash it and does not draw the nonce.
    pub authority: Box<dyn PinAuthority>,
    /// Runs after the guard is installed and before the overlay is shown.
    pub while_arming: Option<Box<dyn FnOnce() + Send>>,
}

pub(crate) enum PipeCommand {
    Arm {
        message: Option<String>,
        look: Option<LockScreenLook>,
    },
    Disarm,
    OsLock,
    Quit,
    Methods {
        pin: bool,
        password: bool,
        hello: bool,
        order: Vec<String>,
    },
    StartPassthrough {
        timeout_ms: u64,
    },
    StopPassthrough,
    Backoff {
        ms: u64,
        password_path: bool,
        password_exhausted: bool,
    },
}

pub(crate) enum PipeReport {
    Ready {
        monitors: u32,
    },
    Heartbeat {
        seq: u64,
        guard: GuardHealth,
        overlay: OverlayHealth,
    },
    Secret {
        method: u8,
        secret: Secret,
    },
    RequestHello,
    GuardDown,
}

struct NeverGrant;

impl PinAuthority for NeverGrant {
    fn decide(&mut self, _secret: &Secret, _allow_grant: bool) -> PinDecision {
        PinDecision::Deny
    }
}

pub struct DevError {
    message: String,
}

impl DevError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for DevError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::fmt::Debug for DevError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DevError")
            .field("message", &self.message)
            .finish()
    }
}

impl std::error::Error for DevError {}

pub struct DevLock {
    shared: Arc<Shared>,
    ui: Option<JoinHandle<()>>,
    elapsed: Duration,
}

impl DevLock {
    pub fn arm(config: DevConfig) -> Result<Self, DevError> {
        #[cfg(feature = "dev-launch")]
        let _ = crate::dev_launch_marker_bytes();
        let shared = Shared::new(config.authority, config.while_arming);
        let worker = Arc::clone(&shared);
        let (tx, rx) = std::sync::mpsc::channel();
        let ui = thread::spawn(move || {
            let on_panic = Arc::clone(&worker);
            let panicked = std::panic::catch_unwind(AssertUnwindSafe(|| ui_main(worker, tx)));
            if panicked.is_err() {
                // The window thread is gone, so nothing is left to draw the
                // overlay or take a PIN. Try the OS lock, then drop the hooks.
                // Leaving them installed would swallow input with no UI.
                emergency(&on_panic);
                if on_panic.pipe_mode.load(Ordering::Acquire) {
                    publish(&on_panic, PipeReport::GuardDown);
                    std::process::exit(1);
                }
            }
        });
        match rx.recv_timeout(Duration::from_secs(8)) {
            Ok(Ok(elapsed)) => Ok(Self {
                shared,
                ui: Some(ui),
                elapsed,
            }),
            Ok(Err(error)) => {
                let _ = ui.join();
                release_session(&shared);
                Err(error)
            }
            Err(_) => {
                shared.stop.store(true, Ordering::Release);
                let thread_id = shared.ui_thread_id.load(Ordering::Acquire);
                if thread_id != 0 {
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                            thread_id,
                            windows::Win32::UI::WindowsAndMessaging::WM_QUIT,
                            windows::Win32::Foundation::WPARAM(0),
                            windows::Win32::Foundation::LPARAM(0),
                        );
                    }
                }
                let _ = ui.join();
                release_session(&shared);
                Err(DevError::new("lock host did not finish arming"))
            }
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    pub fn is_locked(&self) -> bool {
        self.shared.locked.load(Ordering::Acquire)
    }

    pub fn prompt_open(&self) -> bool {
        self.shared.prompt_open.load(Ordering::Acquire)
    }

    pub fn pin_chars(&self) -> u32 {
        self.shared.pin_chars.load(Ordering::Acquire)
    }

    pub fn overlay_windows(&self) -> Vec<isize> {
        self.shared
            .windows
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    /// Makes `lock_or_disconnect` return `decide(false, false)` without
    /// calling `LockWorkStation` or `WTSDisconnectSession`.
    #[cfg(feature = "simulated-physical")]
    pub fn stub_os_lock_unavailable(&self) {
        self.shared.os_lock_stub.store(1, Ordering::Release);
    }

    pub fn os_lock_attempts(&self) -> u32 {
        self.shared.os_lock_attempts.load(Ordering::Acquire)
    }

    pub fn os_lock_error(&self) -> bool {
        self.shared.os_lock_error.load(Ordering::Acquire)
    }

    pub fn overlay_notice(&self) -> Option<&'static str> {
        if self.os_lock_error() {
            Some(overlay::OS_LOCK_NOTICE)
        } else {
            None
        }
    }

    /// Same flag the liveness thread sets when the marker is missed.
    pub fn signal_guard_down(&self) {
        self.shared.fail.store(true, Ordering::Release);
    }

    #[cfg(feature = "simulated-physical")]
    pub fn ignore_liveness_marker(&self) {
        self.shared
            .ignore_liveness_marker
            .store(true, Ordering::Release);
    }

    #[cfg(feature = "simulated-physical")]
    pub fn hold_heartbeats(&self) {
        self.shared.hold_heartbeats.store(true, Ordering::Release);
    }

    /// Test-only: enters credential passthrough targeting a stand-in
    /// credential window for up to `timeout` (capped at 60 s).
    #[cfg(feature = "simulated-physical")]
    pub fn start_test_passthrough(&self, cred_hwnd: isize, timeout: Duration) {
        let capped = timeout.min(Duration::from_millis(crate::PASSTHROUGH_MAX_MS));
        self.shared
            .test_cred_hwnd
            .store(cred_hwnd, Ordering::Release);
        *self
            .shared
            .passthrough_deadline
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(Instant::now() + capped);
        self.shared
            .passthrough_active
            .store(true, Ordering::Release);
        refresh_passthrough(&self.shared);
    }

    #[cfg(feature = "simulated-physical")]
    pub fn stop_test_passthrough(&self) {
        stop_passthrough(&self.shared);
    }

    pub fn heartbeat_missed(&self) -> bool {
        self.shared.heartbeat_missed.load(Ordering::Acquire)
    }

    #[cfg(feature = "simulated-physical")]
    pub fn panic_window_thread(&self) {
        self.shared.panic_window.store(true, Ordering::Release);
    }

    /// Wakes the hook thread so its message loop panics. A panic inside the
    /// callback is caught there and does not use this flag.
    #[cfg(feature = "simulated-physical")]
    pub fn panic_hook_thread(&self) {
        self.shared.panic_hook.store(true, Ordering::Release);
        let thread_id = self.shared.hook_thread_id.load(Ordering::Acquire);
        if thread_id != 0 {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    thread_id,
                    0,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
    }

    #[cfg(feature = "simulated-physical")]
    pub fn panic_liveness_thread(&self) {
        self.shared.panic_liveness.store(true, Ordering::Release);
    }

    /// The next hook callback panics. The catch swallows that event and asks
    /// the window thread to try the OS lock.
    #[cfg(feature = "simulated-physical")]
    pub fn panic_in_callback(&self) {
        self.shared.panic_in_callback.store(true, Ordering::Release);
    }

    /// Installs the service panic hook. A panic on the hook thread tries the
    /// OS lock and then releases the guard without joining that thread.
    /// Panics on any other thread are forwarded to the hook that was current.
    #[cfg(feature = "simulated-physical")]
    pub fn install_service_panic_hook(&self) {
        let previous = std::panic::take_hook();
        let shared = Arc::clone(&self.shared);
        std::panic::set_hook(Box::new(move |info| {
            if guard::current_thread_is_hook(&shared) {
                host_panic_hook(&shared, info);
            } else {
                previous(info);
            }
        }));
    }

    /// The service panic hook ran on the hook thread. The callback-panic test
    /// uses this to prove the self-join path returned.
    #[cfg(feature = "simulated-physical")]
    pub fn panic_hook_ran_on_hook_thread(&self) -> bool {
        self.shared
            .panic_hook_on_hook_thread
            .load(Ordering::Acquire)
    }

    /// The hook thread has been joined. Its id is 0 only after `remove`.
    /// Tests wait for this before sending a key that must reach the probe.
    /// The product path tries the OS lock first and drops the hooks only
    /// when that lock is unavailable.
    #[cfg(feature = "simulated-physical")]
    pub fn hooks_removed(&self) -> bool {
        self.shared.hook_thread_id.load(Ordering::Acquire) == 0
    }
}

impl Drop for DevLock {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        let thread_id = self.shared.ui_thread_id.load(Ordering::Acquire);
        if thread_id != 0 {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    thread_id,
                    windows::Win32::UI::WindowsAndMessaging::WM_QUIT,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
        if let Some(ui) = self.ui.take() {
            let _ = ui.join();
        }
        release_session(&self.shared);
    }
}

pub(crate) struct Shared {
    pub queue: EventQueue,
    pub last_event: AtomicU64,
    pub last_physical_ms: AtomicU64,
    pub saw_physical: AtomicBool,
    pub marker_seen: AtomicU64,
    pub mouse_marker_seen: AtomicU64,
    pub wake: AtomicU64,
    pub prompt_open: AtomicBool,
    pub pin_chars: AtomicU32,
    pub prompt_method: AtomicU8,
    pub offer_pin: AtomicBool,
    pub offer_password: AtomicBool,
    pub shift_down: AtomicBool,
    pub ctrl_down: AtomicBool,
    pub alt_down: AtomicBool,
    pub caps_lock: AtomicBool,
    pub backoff_until: AtomicU64,
    pub password_exhausted: AtomicBool,
    pub locked: AtomicBool,
    pub stop: AtomicBool,
    pub fail: AtomicBool,
    pub hook_thread_id: AtomicU32,
    pub ui_thread_id: AtomicU32,
    pub monitors: AtomicU32,
    pub capture_excluded: AtomicBool,
    pub topmost: AtomicBool,
    pub execution: AtomicBool,
    pub display_changed: AtomicBool,
    /// Cursor position last accepted from an injected move. A swallowed
    /// physical move has already shifted the cursor by the time the hook
    /// runs; `snap_gen` asks the window thread to put it back.
    pub cursor_x: AtomicI32,
    pub cursor_y: AtomicI32,
    pub cursor_gen: AtomicU64,
    pub snap_gen: AtomicU64,
    /// `0` calls Windows. `1` makes both OS lock paths fail. `2` reports a
    /// confirmed workstation lock without calling Windows.
    pub os_lock_stub: AtomicU8,
    pub os_lock_attempts: AtomicU32,
    pub os_lock_unavailable: AtomicBool,
    pub os_lock_error: AtomicBool,
    pub ignore_liveness_marker: AtomicBool,
    pub hold_heartbeats: AtomicBool,
    pub panic_window: AtomicBool,
    pub panic_hook: AtomicBool,
    pub panic_liveness: AtomicBool,
    pub hook_poisoned: AtomicBool,
    #[cfg(feature = "simulated-physical")]
    pub panic_in_callback: AtomicBool,
    /// Panic only on F13. The liveness marker and stray mouse input stay
    /// quiet, so a service test can fire `emergency()` after the host is ready.
    #[cfg(feature = "simulated-physical")]
    pub panic_callback_on_f13: AtomicBool,
    #[cfg(feature = "simulated-physical")]
    pub panic_hook_on_hook_thread: AtomicBool,
    pub failing_closed: AtomicBool,
    pub heartbeat_missed: AtomicBool,
    pub emergency_ran: AtomicBool,
    pub passthrough_active: AtomicBool,
    pub passthrough_open: AtomicBool,
    pub offer_hello: AtomicBool,
    pub method_order: Mutex<Vec<u8>>,
    pub wrong_attempt: AtomicBool,
    pub pass_has_rect: AtomicBool,
    pub pass_left: AtomicI32,
    pub pass_top: AtomicI32,
    pub pass_right: AtomicI32,
    pub pass_bottom: AtomicI32,
    pub passthrough_deadline: Mutex<Option<Instant>>,
    #[cfg(feature = "simulated-physical")]
    pub test_cred_hwnd: AtomicIsize,
    pub windows: Mutex<Vec<isize>>,
    pub hud_windows: Mutex<Vec<isize>>,
    pub hook: Mutex<Option<JoinHandle<()>>>,
    pub liveness: Mutex<Option<JoinHandle<()>>>,
    pub authority: Mutex<Box<dyn PinAuthority>>,
    pub pipe_mode: AtomicBool,
    pub reports: Mutex<Option<std::sync::mpsc::Sender<PipeReport>>>,
    pub commands: Mutex<Option<std::sync::mpsc::Receiver<PipeCommand>>>,
    pub while_arming: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    events_tx: Mutex<std::sync::mpsc::Sender<softlock_core::SessionEvent>>,
    events_rx: Mutex<Option<std::sync::mpsc::Receiver<softlock_core::SessionEvent>>>,
}

impl Shared {
    fn new(
        authority: Box<dyn PinAuthority>,
        while_arming: Option<Box<dyn FnOnce() + Send>>,
    ) -> Arc<Self> {
        let (tx, rx) = std::sync::mpsc::channel();
        Arc::new(Self {
            queue: EventQueue::new(),
            last_event: AtomicU64::new(0),
            last_physical_ms: AtomicU64::new(0),
            saw_physical: AtomicBool::new(false),
            marker_seen: AtomicU64::new(0),
            mouse_marker_seen: AtomicU64::new(0),
            wake: AtomicU64::new(0),
            prompt_open: AtomicBool::new(false),
            pin_chars: AtomicU32::new(0),
            prompt_method: AtomicU8::new(METHOD_PIN),
            offer_pin: AtomicBool::new(true),
            offer_password: AtomicBool::new(true),
            shift_down: AtomicBool::new(false),
            ctrl_down: AtomicBool::new(false),
            alt_down: AtomicBool::new(false),
            caps_lock: AtomicBool::new(false),
            backoff_until: AtomicU64::new(0),
            password_exhausted: AtomicBool::new(false),
            locked: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            fail: AtomicBool::new(false),
            hook_thread_id: AtomicU32::new(0),
            ui_thread_id: AtomicU32::new(0),
            monitors: AtomicU32::new(0),
            capture_excluded: AtomicBool::new(false),
            topmost: AtomicBool::new(false),
            execution: AtomicBool::new(false),
            display_changed: AtomicBool::new(false),
            cursor_x: AtomicI32::new(0),
            cursor_y: AtomicI32::new(0),
            cursor_gen: AtomicU64::new(0),
            snap_gen: AtomicU64::new(0),
            os_lock_stub: AtomicU8::new(0),
            os_lock_attempts: AtomicU32::new(0),
            os_lock_unavailable: AtomicBool::new(false),
            os_lock_error: AtomicBool::new(false),
            ignore_liveness_marker: AtomicBool::new(false),
            hold_heartbeats: AtomicBool::new(false),
            panic_window: AtomicBool::new(false),
            panic_hook: AtomicBool::new(false),
            panic_liveness: AtomicBool::new(false),
            hook_poisoned: AtomicBool::new(false),
            #[cfg(feature = "simulated-physical")]
            panic_in_callback: AtomicBool::new(false),
            #[cfg(feature = "simulated-physical")]
            panic_callback_on_f13: AtomicBool::new(false),
            #[cfg(feature = "simulated-physical")]
            panic_hook_on_hook_thread: AtomicBool::new(false),
            failing_closed: AtomicBool::new(false),
            heartbeat_missed: AtomicBool::new(false),
            emergency_ran: AtomicBool::new(false),
            passthrough_active: AtomicBool::new(false),
            passthrough_open: AtomicBool::new(false),
            offer_hello: AtomicBool::new(false),
            method_order: Mutex::new(vec![METHOD_PIN, METHOD_PASSWORD]),
            wrong_attempt: AtomicBool::new(false),
            pass_has_rect: AtomicBool::new(false),
            pass_left: AtomicI32::new(0),
            pass_top: AtomicI32::new(0),
            pass_right: AtomicI32::new(0),
            pass_bottom: AtomicI32::new(0),
            passthrough_deadline: Mutex::new(None),
            #[cfg(feature = "simulated-physical")]
            test_cred_hwnd: AtomicIsize::new(0),
            windows: Mutex::new(Vec::new()),
            hud_windows: Mutex::new(Vec::new()),
            hook: Mutex::new(None),
            liveness: Mutex::new(None),
            authority: Mutex::new(authority),
            pipe_mode: AtomicBool::new(false),
            reports: Mutex::new(None),
            commands: Mutex::new(None),
            while_arming: Mutex::new(while_arming),
            events_tx: Mutex::new(tx),
            events_rx: Mutex::new(Some(rx)),
        })
    }

    pub(crate) fn take_events(&self) -> std::sync::mpsc::Receiver<softlock_core::SessionEvent> {
        self.events_rx
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take()
            .unwrap_or_else(|| {
                let (tx, rx) = std::sync::mpsc::channel();
                *self
                    .events_tx
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner()) = tx;
                rx
            })
    }

    pub(crate) fn physical_ms(&self) -> Option<u64> {
        if self.saw_physical.load(Ordering::Acquire) {
            Some(self.last_physical_ms.load(Ordering::Acquire))
        } else {
            None
        }
    }
}

fn ui_main(shared: Arc<Shared>, ready: std::sync::mpsc::Sender<Result<Duration, DevError>>) {
    apply_simulated_environment(&shared);
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        shared.ui_thread_id.store(
            windows::Win32::System::Threading::GetCurrentThreadId(),
            Ordering::Release,
        );
    }
    if shared.pipe_mode.load(Ordering::Acquire) && !wait_for_arm(&shared) {
        let _ = ready.send(Err(DevError::new("lock host stopped before arming")));
        return;
    }
    #[cfg(feature = "live-fail-closed")]
    if host_ready_fault() == Some("exit") {
        let _ = ready.send(Err(DevError::new("lock host exited before HostReady")));
        std::process::exit(3);
    }
    let mut controller = LockController::new(WinPlatform::new(Arc::clone(&shared)));
    let started = Instant::now();
    controller.handle(Event::LockRequested {
        source: LockSource::LocalApi,
    });
    let elapsed = started.elapsed();
    if !matches!(controller.state(), LockState::Locked { .. }) {
        shutdown(&shared);
        let _ = ready.send(Err(DevError::new("arming did not reach the locked state")));
        return;
    }
    shared.locked.store(true, Ordering::Release);
    failclosed::publish_armed_host();
    #[cfg(feature = "live-fail-closed")]
    if host_ready_fault() == Some("hold") {
        while !shared.stop.load(Ordering::Acquire) {
            if !pump_message() && shared.stop.load(Ordering::Acquire) {
                break;
            }
        }
        shutdown(&shared);
        let _ = ready.send(Err(DevError::new("lock host held HostReady")));
        return;
    }
    // Before Ready. Lock returns only after Ready, and the test then sends
    // F13. Liveness and mouse input do not trip this flag.
    #[cfg(feature = "simulated-physical")]
    if std::env::var("SOFTLOCK_PANIC").ok().as_deref() == Some("callback") {
        shared.panic_callback_on_f13.store(true, Ordering::Release);
    }
    publish(
        &shared,
        PipeReport::Ready {
            monitors: shared.monitors.load(Ordering::Acquire),
        },
    );
    if ready.send(Ok(elapsed)).is_err() {
        shutdown(&shared);
        return;
    }
    {
        let liveness_shared = Arc::clone(&shared);
        let worker = thread::spawn(move || guard::liveness(liveness_shared));
        *shared
            .liveness
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(worker);
    }
    let mut entry = PinEntry::default();
    let mut last_minute = overlay::minute_now();
    let mut clock = Instant::now();
    let mut os_retry_at: Option<Instant> = None;
    let mut guard_down_sent_at: Option<Instant> = None;
    let mut service_gone = false;
    let mut quit_tried = false;
    loop {
        if shared.panic_window.load(Ordering::Acquire) {
            panic!("lock host window thread");
        }
        advance_clock(&mut controller, &shared, &mut clock);
        note_controller(&controller, &shared);
        refresh_passthrough(&shared);
        guard::restore_cursor(&shared);
        if shared.stop.load(Ordering::Acquire) {
            break;
        }
        match next_command(&shared) {
            Some(PipeCommand::Disarm) => break,
            Some(PipeCommand::OsLock) => failclosed::schedule_workstation_lock(),
            Some(PipeCommand::Quit) => service_gone = true,
            Some(PipeCommand::Arm { message, look }) => apply_arm_look(message, look),
            Some(PipeCommand::Methods {
                pin,
                password,
                hello,
                order,
            }) => apply_methods(&shared, pin, password, hello, &order),
            Some(PipeCommand::StartPassthrough { timeout_ms }) => {
                start_passthrough(&shared, timeout_ms);
            }
            Some(PipeCommand::StopPassthrough) => stop_passthrough(&shared),
            Some(PipeCommand::Backoff {
                ms,
                password_path,
                password_exhausted,
            }) => apply_prompt(&shared, &mut entry, ms, password_path, password_exhausted),
            None => {}
        }
        if service_gone {
            arm_quit_lock(&mut quit_tried, controller.state());
        }
        if let Some(result) = take_quit_os_lock()
            && apply_quit_os_lock(&shared, &mut controller, result)
        {
            break;
        }
        if service_gone && failclosed::replacement_host_armed() {
            break;
        }
        if shared.fail.swap(false, Ordering::AcqRel) {
            if shared.pipe_mode.load(Ordering::Acquire) && !service_gone {
                // Report GuardDown to the service so it can cleanly dismiss
                // Windows Hello, clear DisableLockWorkstation, and coordinate
                // LockWorkStation() instead of disconnecting the console session.
                if guard_down_sent_at.is_none() {
                    guard_down_sent_at = Some(Instant::now());
                    publish(&shared, PipeReport::GuardDown);
                }
            } else {
                report_guard_down(&mut controller, &shared);
                note_controller(&controller, &shared);
                // A poisoned callback cannot take a PIN. If the OS lock did not
                // engage, drop the hooks the same way a window-thread panic does.
                if shared.hook_poisoned.load(Ordering::Acquire)
                    && shared.os_lock_unavailable.load(Ordering::Acquire)
                {
                    emergency(&shared);
                    break;
                }
            }
        }
        if let Some(sent_at) = guard_down_sent_at
            && sent_at.elapsed() >= Duration::from_secs(4)
        {
            guard_down_sent_at = None;
            report_guard_down(&mut controller, &shared);
            note_controller(&controller, &shared);
            if shared.hook_poisoned.load(Ordering::Acquire)
                && shared.os_lock_unavailable.load(Ordering::Acquire)
            {
                emergency(&shared);
                break;
            }
        }
        retry_os_lock(&mut controller, &shared, &mut os_retry_at);
        // A display change rebuilds the overlay; `create` shows the new set
        // before it destroys the old one.
        if shared.display_changed.swap(false, Ordering::AcqRel) && overlay::create(&shared).is_err()
        {
            report_guard_down(&mut controller, &shared);
            note_controller(&controller, &shared);
        }
        // OS lock confirmed: the controller already disarmed. Leave.
        // Unavailable: stay. The guard, the overlay, and the PIN remain.
        if matches!(controller.state(), LockState::OsLocked { .. }) {
            break;
        }
        if matches!(controller.state(), LockState::FailingClosed { .. })
            && !shared.os_lock_unavailable.load(Ordering::Acquire)
        {
            break;
        }
        let minute = overlay::minute_now();
        if minute != last_minute {
            last_minute = minute;
            overlay::invalidate(&shared);
        }
        drain(&mut controller, &shared, &mut entry);
        if !shared.locked.load(Ordering::Acquire) {
            break;
        }
        if !pump_message() && shared.stop.load(Ordering::Acquire) {
            break;
        }
    }
    entry.bytes.zeroize();
    shutdown(&shared);
}

/// The controller clock does not move unless told. Wall time is fed in here
/// so a backoff can expire and so a missed heartbeat can fail closed. While
/// the hook is healthy the advance is split into one interval at a time and
/// a heartbeat is sent after each step. A verify can block this thread for
/// longer than three intervals; one jump of that size would look like a
/// dead hook. Holding heartbeats lets the watchdog run for real.
fn advance_clock(
    controller: &mut LockController<WinPlatform>,
    shared: &Shared,
    clock: &mut Instant,
) {
    let now = Instant::now();
    let delta = now.saturating_duration_since(*clock);
    *clock = now;
    if delta.is_zero() {
        return;
    }
    let healthy = !shared.hold_heartbeats.load(Ordering::Acquire)
        && !shared.fail.load(Ordering::Acquire)
        && matches!(controller.state(), LockState::Locked { .. });
    if !healthy {
        controller.handle(Event::AdvanceTime(delta));
        return;
    }
    let mut left = delta;
    while !left.is_zero() {
        let step = left.min(HEARTBEAT_INTERVAL);
        controller.handle(Event::AdvanceTime(step));
        left = left.saturating_sub(step);
        if !matches!(controller.state(), LockState::Locked { .. }) {
            break;
        }
        beat(controller, shared);
    }
}

/// `hold` never sends `HostReady`. `exit` ends the process before the hooks.
/// Both are ignored unless this binary was built with `live-fail-closed` and
/// the machine is a hosted runner that is allowed to lock.
#[cfg(feature = "live-fail-closed")]
fn host_ready_fault() -> Option<&'static str> {
    if softlock_windows::runner_may_lock().is_err() {
        return None;
    }
    match std::env::var("SOFTLOCK_HOST_READY").ok().as_deref() {
        Some("hold") => Some("hold"),
        Some("exit") => Some("exit"),
        _ => None,
    }
}

fn force_unhealthy_guard() -> bool {
    #[cfg(feature = "live-fail-closed")]
    {
        if softlock_windows::runner_may_lock().is_err() {
            return false;
        }
        match std::env::var("SOFTLOCK_FORCE_GUARD_DOWN") {
            Ok(value) if value == "1" => true,
            Ok(value) => std::path::Path::new(&value).is_file(),
            Err(_) => false,
        }
    }
    #[cfg(not(feature = "live-fail-closed"))]
    {
        false
    }
}

fn beat(controller: &mut LockController<WinPlatform>, shared: &Shared) {
    if shared.hold_heartbeats.load(Ordering::Acquire) {
        return;
    }
    if !matches!(controller.state(), LockState::Locked { .. }) {
        return;
    }
    let seq = controller.next_heartbeat_seq();
    let guard = GuardHealth {
        hook_alive: !force_unhealthy_guard(),
        last_physical_input_ms: shared.physical_ms(),
    };
    let overlay = Overlay::health(controller.platform());
    controller.handle(Event::Heartbeat(HeartbeatReport {
        seq,
        guard,
        overlay,
    }));
    publish(
        shared,
        PipeReport::Heartbeat {
            seq,
            guard,
            overlay,
        },
    );
}

fn note_controller(controller: &LockController<WinPlatform>, shared: &Shared) {
    if let LockState::FailingClosed { reason } = controller.state() {
        shared.failing_closed.store(true, Ordering::Release);
        if matches!(reason, FailReason::HeartbeatMissed) {
            shared.heartbeat_missed.store(true, Ordering::Release);
        }
    }
}

fn retry_os_lock(
    controller: &mut LockController<WinPlatform>,
    shared: &Shared,
    os_retry_at: &mut Option<Instant>,
) {
    if !shared.os_lock_unavailable.load(Ordering::Acquire) {
        return;
    }
    let due = os_retry_at.get_or_insert_with(|| Instant::now() + OS_LOCK_RETRY);
    if Instant::now() < *due {
        return;
    }
    *due = Instant::now() + OS_LOCK_RETRY;
    match failclosed::lock_or_disconnect(failclosed::console_session()) {
        RealLock::Unavailable => {
            shared.os_lock_error.store(true, Ordering::Release);
            overlay::invalidate(shared);
        }
        RealLock::Workstation | RealLock::Disconnected => {
            shared.os_lock_unavailable.store(false, Ordering::Release);
            shared.os_lock_error.store(false, Ordering::Release);
            controller.handle(Event::OsLockConfirmed);
        }
    }
}

/// OS lock, then hooks. The hook thread must not join itself; `remove` skips
/// that join. The OS lock attempt stays first.
fn host_panic_hook(shared: &Shared, info: &std::panic::PanicHookInfo) {
    eprintln!("lock host panic: {info}");
    #[cfg(feature = "simulated-physical")]
    if guard::current_thread_is_hook(shared) {
        shared
            .panic_hook_on_hook_thread
            .store(true, Ordering::Release);
    }
    // OS lock before any join. `remove` joins the hook thread, and this hook
    // is that thread when a callback panics. Unhooking from inside the
    // callback also leaves SendInput broken, so the callback path only asks
    // the hook thread to exit after it returns.
    let _ = failclosed::lock_or_disconnect(failclosed::console_session());
    if guard::in_hook_callback() {
        shared.stop.store(true, Ordering::Release);
        let thread_id = shared.hook_thread_id.load(Ordering::Acquire);
        if thread_id != 0 {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                    thread_id,
                    windows::Win32::UI::WindowsAndMessaging::WM_QUIT,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
        if shared.pipe_mode.load(Ordering::Acquire) {
            publish(shared, PipeReport::GuardDown);
            std::process::exit(1);
        }
        return;
    }
    emergency(shared);
    if shared.pipe_mode.load(Ordering::Acquire) {
        publish(shared, PipeReport::GuardDown);
        std::process::exit(1);
    }
}

/// OS lock, then hooks. Used when a lock-host thread panics. Does not join
/// the caller: the hook and liveness threads can be the caller.
pub(crate) fn worker_panic(shared: &Shared) {
    let _ = failclosed::lock_or_disconnect(failclosed::console_session());
    shared.fail.store(true, Ordering::Release);
}

fn emergency(shared: &Shared) {
    if shared.emergency_ran.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = failclosed::lock_or_disconnect(failclosed::console_session());
    release_session(shared);
    shared.locked.store(false, Ordering::Release);
}

pub(crate) fn installed_session() -> Option<&'static Shared> {
    let pointer = SESSION.load(Ordering::Acquire);
    if pointer.is_null() {
        None
    } else {
        Some(unsafe { &*pointer })
    }
}

fn report_guard_down(controller: &mut LockController<WinPlatform>, shared: &Shared) {
    if !matches!(
        controller.state(),
        LockState::Locked { .. } | LockState::Arming { .. }
    ) {
        return;
    }
    let seq = controller.next_heartbeat_seq();
    controller.handle(Event::Heartbeat(HeartbeatReport {
        seq,
        guard: GuardHealth {
            hook_alive: false,
            last_physical_input_ms: shared.physical_ms(),
        },
        overlay: Overlay::health(controller.platform()),
    }));
}

fn shutdown(shared: &Shared) {
    release_session(shared);
    failclosed::clear_armed_host();
    shared.locked.store(false, Ordering::Release);
}

const QUIT_IDLE: u8 = 0;
const QUIT_RUNNING: u8 = 1;
const QUIT_WORKSTATION: u8 = 2;
const QUIT_DISCONNECTED: u8 = 3;
const QUIT_UNAVAILABLE: u8 = 4;
const QUIT_DONE: u8 = 5;

/// The quit path's OS lock. The window thread only reads the result.
static QUIT_OS: AtomicU8 = AtomicU8::new(QUIT_IDLE);

/// The quit tests share `QUIT_OS` and the held OS-lock flag.
#[cfg(all(test, feature = "simulated-physical"))]
static QUIT_TEST: Mutex<()> = Mutex::new(());

/// Quit is the service pipe closing. The OS lock can take the whole
/// confirmation budget, so it runs off the window thread. The hooks stay
/// until the result says the session is locked, or another host has armed.
/// A service crash locks the workstation only while the session is guarded.
/// Unlocked, unlocking, recovering, and an already OS-locked session stay as they are.
fn service_quit_locks(state: &LockState) -> bool {
    matches!(
        state,
        LockState::Locked { .. } | LockState::Arming { .. } | LockState::FailingClosed { .. }
    )
}

/// `quit_tried` stays false while the session is unguarded, so a crash during
/// unlock or recovery still locks once the session is Locked or FailingClosed.
fn arm_quit_lock(quit_tried: &mut bool, state: &LockState) -> bool {
    if *quit_tried || !service_quit_locks(state) {
        return false;
    }
    *quit_tried = true;
    schedule_quit_os_lock();
    true
}

fn schedule_quit_os_lock() {
    if QUIT_OS
        .compare_exchange(QUIT_IDLE, QUIT_RUNNING, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    thread::spawn(|| {
        let result = failclosed::lock_or_disconnect(failclosed::console_session());
        let code = match result {
            RealLock::Workstation => QUIT_WORKSTATION,
            RealLock::Disconnected => QUIT_DISCONNECTED,
            RealLock::Unavailable => QUIT_UNAVAILABLE,
        };
        QUIT_OS.store(code, Ordering::Release);
        #[cfg(all(test, feature = "simulated-physical"))]
        failclosed::note_quit_os_finished();
    });
}

fn take_quit_os_lock() -> Option<RealLock> {
    let code = QUIT_OS.load(Ordering::Acquire);
    let result = match code {
        QUIT_WORKSTATION => RealLock::Workstation,
        QUIT_DISCONNECTED => RealLock::Disconnected,
        QUIT_UNAVAILABLE => RealLock::Unavailable,
        _ => return None,
    };
    if QUIT_OS
        .compare_exchange(code, QUIT_DONE, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return None;
    }
    Some(result)
}

fn apply_quit_os_lock(
    shared: &Shared,
    controller: &mut LockController<WinPlatform>,
    result: RealLock,
) -> bool {
    let guarded = matches!(
        controller.state(),
        LockState::Locked { .. } | LockState::Arming { .. } | LockState::FailingClosed { .. }
    );
    if !guarded {
        return false;
    }
    match result {
        RealLock::Workstation | RealLock::Disconnected => {
            if matches!(
                controller.state(),
                LockState::Locked { .. } | LockState::Arming { .. }
            ) {
                report_guard_down(controller, shared);
            }
            if !matches!(controller.state(), LockState::OsLocked { .. }) {
                controller.handle(Event::OsLockConfirmed);
            }
            matches!(controller.state(), LockState::OsLocked { .. })
        }
        RealLock::Unavailable => {
            shared.os_lock_unavailable.store(true, Ordering::Release);
            false
        }
    }
}

pub(crate) fn release_session(shared: &Shared) {
    overlay::destroy(shared);
    guard::remove(shared);
    failclosed::clear_execution_state(shared);
}

fn pump_message() -> bool {
    unsafe {
        let mut message = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        let pending = windows::Win32::UI::WindowsAndMessaging::PeekMessageW(
            &mut message,
            None,
            0,
            0,
            windows::Win32::UI::WindowsAndMessaging::PM_REMOVE,
        );
        if !pending.as_bool() {
            thread::sleep(Duration::from_millis(5));
            return true;
        }
        if message.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
            return false;
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::TranslateMessage(&message);
        let _ = windows::Win32::UI::WindowsAndMessaging::DispatchMessageW(&message);
        true
    }
}

struct PinEntry {
    bytes: Vec<u8>,
    chars: u32,
    layout: windows::Win32::UI::Input::KeyboardAndMouse::HKL,
    /// One mark per typed password slot, including keys that did not finish.
    marks: Vec<crate::key_decode::PasswordKeyMark>,
    /// A password key produced no character. Submitting would guess.
    untranslated: bool,
    /// `ToUnicodeEx` is waiting for the next key to compose this one.
    dead_pending: bool,
}

impl Default for PinEntry {
    fn default() -> Self {
        Self {
            // UTF-8 is at most four bytes per character. Pre-sizing means a
            // full PIN cannot reallocate and leave an old copy behind.
            bytes: Vec::with_capacity(PIN_CHAR_LIMIT as usize * 4),
            chars: 0,
            layout: windows::Win32::UI::Input::KeyboardAndMouse::HKL(std::ptr::null_mut()),
            marks: Vec::new(),
            untranslated: false,
            dead_pending: false,
        }
    }
}

impl Drop for PinEntry {
    fn drop(&mut self) {
        self.bytes.zeroize();
        self.chars = 0;
    }
}

fn drain(controller: &mut LockController<WinPlatform>, shared: &Shared, entry: &mut PinEntry) {
    while let Some(event) = shared.queue.pop() {
        match event.kind {
            KIND_KEY => on_key(controller, shared, entry, event),
            KIND_CLICK | KIND_WHEEL if !shared.prompt_open.load(Ordering::Acquire) => {
                open_prompt(controller, shared, entry);
            }
            _ => {}
        }
    }
    let wakes = shared.wake.swap(0, Ordering::AcqRel);
    if wakes > 0 && !shared.prompt_open.load(Ordering::Acquire) {
        open_prompt(controller, shared, entry);
    }
}

fn open_prompt(
    controller: &mut LockController<WinPlatform>,
    shared: &Shared,
    entry: &mut PinEntry,
) {
    if shared.prompt_open.swap(true, Ordering::AcqRel) {
        return;
    }
    entry.layout = owner_layout();
    let caps = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x14) } & 1 != 0;
    shared.caps_lock.store(caps, Ordering::Release);
    controller.handle(Event::PromptOpened {
        method: current_method(shared),
    });
    if shared.prompt_method.load(Ordering::Acquire) == METHOD_HELLO
        && shared.pipe_mode.load(Ordering::Acquire)
    {
        publish(shared, PipeReport::RequestHello);
    }
    overlay::invalidate(shared);
}

fn on_key(
    controller: &mut LockController<WinPlatform>,
    shared: &Shared,
    entry: &mut PinEntry,
    event: RawEvent,
) {
    if !shared.prompt_open.load(Ordering::Acquire) {
        open_prompt(controller, shared, entry);
        return;
    }
    const VK_BACK: u16 = 0x08;
    const VK_TAB: u16 = 0x09;
    const VK_RETURN: u16 = 0x0D;
    if in_backoff(shared) {
        return;
    }
    if event.vk == VK_TAB {
        switch_method(shared, entry);
        return;
    }
    if shared.prompt_method.load(Ordering::Acquire) == METHOD_HELLO {
        if event.vk == VK_RETURN && shared.pipe_mode.load(Ordering::Acquire) {
            publish(shared, PipeReport::RequestHello);
            return;
        }
        let target_method = if shared.offer_pin.load(Ordering::Acquire) {
            Some(METHOD_PIN)
        } else if shared.offer_password.load(Ordering::Acquire) {
            Some(METHOD_PASSWORD)
        } else {
            None
        };
        if let Some(next_method) = target_method
            && event.vk != VK_BACK
            && matches!(
                translate(entry.layout, event, next_method == METHOD_PASSWORD),
                crate::key_decode::DecodedKey::Text(_)
            )
        {
            shared.prompt_method.store(next_method, Ordering::Release);
            shared.wrong_attempt.store(false, Ordering::Release);
        } else {
            return;
        }
    }
    if event.vk == VK_RETURN {
        submit(controller, shared, entry);
        return;
    }
    if event.vk == VK_BACK {
        pop_char(entry);
        shared.pin_chars.store(entry.chars, Ordering::Release);
        overlay::invalidate(shared);
        return;
    }
    let limit = if shared.prompt_method.load(Ordering::Acquire) == METHOD_PASSWORD {
        PASSWORD_CHAR_LIMIT
    } else {
        PIN_CHAR_LIMIT
    };
    if entry.chars >= limit {
        return;
    }
    let password = shared.prompt_method.load(Ordering::Acquire) == METHOD_PASSWORD;
    match translate(entry.layout, event, password) {
        crate::key_decode::DecodedKey::Text(mut encoded) => {
            shared.wrong_attempt.store(false, Ordering::Release);
            if password {
                entry.marks.push(crate::key_decode::PasswordKeyMark::Text);
            }
            entry.bytes.extend_from_slice(&encoded);
            encoded.zeroize();
            entry.chars = entry.chars.saturating_add(1);
            refresh_password_flags(entry);
            shared.pin_chars.store(entry.chars, Ordering::Release);
            overlay::invalidate(shared);
        }
        other if password && crate::key_decode::password_key_failed(event.vk, &other) => {
            entry
                .marks
                .push(crate::key_decode::password_key_mark(&other));
            entry.chars = entry.chars.saturating_add(1);
            refresh_password_flags(entry);
            shared.pin_chars.store(entry.chars, Ordering::Release);
            overlay::invalidate(shared);
        }
        _ => {}
    }
}

fn submit(controller: &mut LockController<WinPlatform>, shared: &Shared, entry: &mut PinEntry) {
    let password = current_method(shared).as_str() == MethodId::os_password().as_str();
    if password && !crate::key_decode::password_may_submit(entry.untranslated, entry.dead_pending) {
        entry.bytes.zeroize();
        entry.chars = 0;
        entry.marks.clear();
        entry.untranslated = false;
        entry.dead_pending = false;
        shared.pin_chars.store(0, Ordering::Release);
        overlay::invalidate(shared);
        return;
    }
    #[cfg(feature = "live-fail-closed")]
    note_test_pin(entry.bytes.len());
    let secret = Secret::new(&entry.bytes);
    // `Zeroize` for `Vec` clears the length and keeps the allocation, so the
    // next PIN reuses this buffer instead of abandoning a copy.
    entry.bytes.zeroize();
    entry.chars = 0;
    entry.marks.clear();
    // `pin_chars` stays at the submitted length until the hash and the
    // controller have finished. Publishing zero first lets the next PIN's
    // keys queue during Argon2 and then look lost to a short wait.
    let finish = |shared: &Shared| {
        shared.pin_chars.store(0, Ordering::Release);
        overlay::invalidate(shared);
    };
    let method = current_method(shared);
    if shared.pipe_mode.load(Ordering::Acquire) {
        publish(
            shared,
            PipeReport::Secret {
                method: shared.prompt_method.load(Ordering::Acquire),
                secret,
            },
        );
        finish(shared);
        return;
    }
    // The host never checks an account password. The Service is the only
    // process that may call the logon API, and this path has no pipe to it.
    if method.as_str() == MethodId::os_password().as_str() {
        controller.handle(Event::SubmitSecret { method, secret });
        finish(shared);
        return;
    }
    // Any PIN, right or wrong, is refused while the controller's backoff is
    // running. `SubmitSecret` is how that refusal is recorded: the controller
    // drops the secret and does not start an unlock.
    if !controller.backoff_delay().is_zero() {
        controller.handle(Event::SubmitSecret {
            method: MethodId::softlock_pin(),
            secret,
        });
        finish(shared);
        return;
    }
    // The service crate decides. A grant carries its nonce. This process does
    // not hash the PIN and does not call `RequestHello`.
    let releasing = matches!(controller.state(), LockState::Locked { .. })
        || (matches!(controller.state(), LockState::FailingClosed { .. })
            && shared.os_lock_unavailable.load(Ordering::Acquire));
    let decision = shared
        .authority
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .decide(&secret, releasing);
    match decision {
        PinDecision::Grant(nonce) => {
            drop(secret);
            apply_granted_nonce(controller, shared, nonce);
            finish(shared);
        }
        PinDecision::Hold => {
            drop(secret);
            finish(shared);
        }
        PinDecision::Deny => {
            controller.handle(Event::SubmitSecret {
                method: MethodId::softlock_pin(),
                secret,
            });
            finish(shared);
        }
    }
}

fn apply_granted_nonce(
    controller: &mut LockController<WinPlatform>,
    shared: &Shared,
    nonce: LaunchNonce,
) {
    let bytes = *nonce.as_bytes();
    controller.handle(Event::AdoptLaunchNonce {
        nonce: LaunchNonce::from_bytes(bytes),
    });
    controller.handle(Event::Verified {
        nonce: LaunchNonce::from_bytes(bytes),
    });
    if matches!(controller.state(), LockState::Unlocked) {
        shared.prompt_open.store(false, Ordering::Release);
        shared.locked.store(false, Ordering::Release);
        return;
    }
    overlay::invalidate(shared);
}

fn pop_char(entry: &mut PinEntry) {
    if entry.chars == 0 {
        return;
    }
    let mark = entry.marks.pop();
    if mark != Some(crate::key_decode::PasswordKeyMark::Untranslated)
        && mark != Some(crate::key_decode::PasswordKeyMark::Dead)
    {
        while entry
            .bytes
            .last()
            .is_some_and(|byte| byte & 0b1100_0000 == 0b1000_0000)
        {
            if let Some(slot) = entry.bytes.last_mut() {
                *slot = 0;
            }
            entry.bytes.pop();
        }
        if let Some(slot) = entry.bytes.last_mut() {
            *slot = 0;
        }
        entry.bytes.pop();
    }
    entry.chars -= 1;
    refresh_password_flags(entry);
}

fn refresh_password_flags(entry: &mut PinEntry) {
    let (untranslated, dead_pending) = crate::key_decode::password_flags(&entry.marks);
    entry.untranslated = untranslated;
    entry.dead_pending = dead_pending;
}

fn translate(
    layout: windows::Win32::UI::Input::KeyboardAndMouse::HKL,
    event: RawEvent,
    password: bool,
) -> crate::key_decode::DecodedKey {
    let mut state = [0u8; 256];
    unsafe {
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardState(&mut state);
    }
    // Ambient Shift, Ctrl, or Alt would change the character. The hook stored
    // the modifiers that were down with this key. Caps Lock is a toggle.
    // AltGr is Ctrl+Alt. A password key that still produces no text is
    // untranslated and is not submitted.
    for modifier in [
        0x10usize, 0x11, 0x12, 0x14, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5,
    ] {
        state[modifier] = 0;
    }
    if event.mods & 1 != 0 {
        state[0x10] = 0x80;
        state[0xA0] = 0x80;
    }
    if event.mods & 2 != 0 && event.mods & 4 != 0 {
        state[0x11] = 0x80;
        state[0xA2] = 0x80;
        state[0x12] = 0x80;
        state[0xA5] = 0x80;
    }
    if event.mods & 8 != 0 {
        state[0x14] = 0x01;
    }
    let index = event.vk as usize;
    if index < state.len() {
        state[index] |= 0x80;
    }
    let mut buffer = [0u16; 8];
    let written = unsafe {
        windows::Win32::UI::Input::KeyboardAndMouse::ToUnicodeEx(
            u32::from(event.vk),
            u32::from(event.scan),
            &state,
            &mut buffer,
            0,
            Some(layout),
        )
    };
    let mut produced = Vec::new();
    if written > 0 {
        let count = usize::try_from(written).unwrap_or(0).min(buffer.len());
        for ch in char::decode_utf16(buffer[..count].iter().copied()).filter_map(Result::ok) {
            if ch.is_control() {
                continue;
            }
            let mut encoded = [0u8; 4];
            let text = ch.encode_utf8(&mut encoded);
            produced.extend_from_slice(text.as_bytes());
            encoded.fill(0);
        }
    }
    buffer.fill(0);
    if !password && produced.is_empty() {
        return match fallback_digit(event.vk) {
            Some(byte) => crate::key_decode::DecodedKey::Text(vec![byte]),
            None => crate::key_decode::DecodedKey::Untranslated,
        };
    }
    crate::key_decode::classify_translation(written, &produced)
}

fn fallback_digit(vk: u16) -> Option<u8> {
    if (u16::from(b'0')..=u16::from(b'9')).contains(&vk) {
        Some(vk as u8)
    } else if (0x60..=0x69).contains(&vk) {
        Some(b'0' + (vk as u8 - 0x60))
    } else {
        None
    }
}

fn owner_layout() -> windows::Win32::UI::Input::KeyboardAndMouse::HKL {
    unsafe {
        let foreground = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
        let thread =
            windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(foreground, None);
        let layout = windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout(thread);
        if layout.0.is_null() {
            windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout(0)
        } else {
            layout
        }
    }
}

#[cfg(feature = "live-fail-closed")]
fn arm_present_physical_arg(requested: bool) {
    if requested && crate::classify::runner_gate() {
        crate::classify::arm_present_physical();
    }
}

#[cfg(feature = "live-fail-closed")]
fn note_test_pin(len: usize) {
    // The journal sign-in case sets this path. The length is not the secret.
    // A release build does not compile this. The runner gate is required
    // even in a live-fail-closed build.
    if !crate::classify::runner_gate() {
        return;
    }
    let Ok(path) = std::env::var("SOFTLOCK_TYPE_PIN") else {
        return;
    };
    if path.is_empty() {
        return;
    }
    let _ = std::fs::write(
        std::path::PathBuf::from(path).with_extension("result"),
        len.to_string(),
    );
}

fn current_method(shared: &Shared) -> MethodId {
    match shared.prompt_method.load(Ordering::Acquire) {
        METHOD_PASSWORD => MethodId::os_password(),
        METHOD_HELLO => MethodId::windows_hello(),
        _ => MethodId::softlock_pin(),
    }
}

fn apply_methods(shared: &Shared, pin: bool, password: bool, hello: bool, order: &[String]) {
    shared.offer_pin.store(pin, Ordering::Release);
    shared.offer_password.store(password, Ordering::Release);
    shared.offer_hello.store(hello, Ordering::Release);
    let mut ordered = Vec::with_capacity(3);
    for name in order {
        let code = match name.as_str() {
            "windows_hello" if hello => Some(METHOD_HELLO),
            "softlock_pin" if pin => Some(METHOD_PIN),
            "os_password" if password => Some(METHOD_PASSWORD),
            _ => None,
        };
        if let Some(m) = code
            && !ordered.contains(&m)
        {
            ordered.push(m);
        }
    }
    for (enabled, m) in [
        (pin, METHOD_PIN),
        (hello, METHOD_HELLO),
        (password, METHOD_PASSWORD),
    ] {
        if enabled && !ordered.contains(&m) {
            ordered.push(m);
        }
    }
    if let Some(&first) = ordered.first() {
        let current = shared.prompt_method.load(Ordering::Acquire);
        let prompt_open = shared.prompt_open.load(Ordering::Acquire);
        if !prompt_open || !ordered.contains(&current) {
            shared.prompt_method.store(first, Ordering::Release);
        }
    }
    *shared
        .method_order
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = ordered;
    if shared.prompt_open.load(Ordering::Acquire) {
        overlay::invalidate(shared);
    }
}

fn switch_method(shared: &Shared, entry: &mut PinEntry) {
    let offered = {
        let stored = shared
            .method_order
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        if !stored.is_empty() {
            stored
        } else {
            let mut fallback = Vec::with_capacity(3);
            if shared.offer_pin.load(Ordering::Acquire) {
                fallback.push(METHOD_PIN);
            }
            if shared.offer_password.load(Ordering::Acquire) {
                fallback.push(METHOD_PASSWORD);
            }
            if shared.offer_hello.load(Ordering::Acquire) {
                fallback.push(METHOD_HELLO);
            }
            fallback
        }
    };
    if offered.len() < 2 {
        return;
    }
    let current = shared.prompt_method.load(Ordering::Acquire);
    let idx = offered.iter().position(|&m| m == current).unwrap_or(0);
    let next = offered[(idx + 1) % offered.len()];
    entry.bytes.zeroize();
    entry.chars = 0;
    entry.marks.clear();
    entry.untranslated = false;
    entry.dead_pending = false;
    shared.prompt_method.store(next, Ordering::Release);
    shared.pin_chars.store(0, Ordering::Release);
    shared.wrong_attempt.store(false, Ordering::Release);
    if next == METHOD_HELLO && shared.pipe_mode.load(Ordering::Acquire) {
        publish(shared, PipeReport::RequestHello);
    }
    overlay::invalidate(shared);
}

fn in_backoff(shared: &Shared) -> bool {
    let until = shared.backoff_until.load(Ordering::Acquire);
    until != 0 && monotonic_tick() < until
}

pub(crate) fn backoff_remaining_secs(shared: &Shared) -> u64 {
    let until = shared.backoff_until.load(Ordering::Acquire);
    let now = monotonic_tick();
    if until > now {
        (until - now).div_ceil(1000)
    } else {
        0
    }
}

fn apply_prompt(
    shared: &Shared,
    entry: &mut PinEntry,
    ms: u64,
    password_path: bool,
    password_exhausted: bool,
) {
    shared.wrong_attempt.store(true, Ordering::Release);
    if !password_path {
        set_backoff(shared, ms);
    }
    shared
        .password_exhausted
        .store(password_exhausted, Ordering::Release);
    if password_exhausted && shared.offer_pin.load(Ordering::Acquire) {
        entry.bytes.zeroize();
        entry.chars = 0;
        entry.marks.clear();
        entry.untranslated = false;
        entry.dead_pending = false;
        shared.pin_chars.store(0, Ordering::Release);
        shared.prompt_method.store(METHOD_PIN, Ordering::Release);
    }
    overlay::invalidate(shared);
}

fn set_backoff(shared: &Shared, ms: u64) {
    if ms == 0 {
        shared.backoff_until.store(0, Ordering::Release);
        return;
    }
    shared
        .backoff_until
        .store(monotonic_tick().saturating_add(ms), Ordering::Release);
    overlay::invalidate(shared);
}

fn monotonic_tick() -> u64 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

fn publish(shared: &Shared, report: PipeReport) {
    if let Some(sender) = shared
        .reports
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .as_ref()
    {
        let _ = sender.send(report);
    }
}

fn next_command(shared: &Shared) -> Option<PipeCommand> {
    shared
        .commands
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .as_mut()
        .and_then(|commands| commands.try_recv().ok())
}

fn wait_for_arm(shared: &Shared) -> bool {
    loop {
        if shared.stop.load(Ordering::Acquire) {
            return false;
        }
        let command = {
            let mut guard = shared
                .commands
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            guard.as_mut().and_then(|commands| {
                match commands.recv_timeout(Duration::from_millis(50)) {
                    Ok(cmd) => Some(cmd),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Some(PipeCommand::Quit),
                }
            })
        };
        match command {
            Some(PipeCommand::Arm { message, look }) => {
                apply_arm_look(message, look);
                return true;
            }
            Some(PipeCommand::Disarm) => return false,
            Some(PipeCommand::Methods {
                pin,
                password,
                hello,
                order,
            }) => apply_methods(shared, pin, password, hello, &order),
            Some(PipeCommand::StartPassthrough { .. } | PipeCommand::StopPassthrough) => {}
            Some(PipeCommand::Backoff {
                ms,
                password_path,
                password_exhausted,
            }) => {
                if !password_path {
                    set_backoff(shared, ms);
                }
                shared
                    .password_exhausted
                    .store(password_exhausted, Ordering::Release);
                overlay::invalidate(shared);
            }
            Some(PipeCommand::OsLock) => failclosed::schedule_workstation_lock(),
            // Hooks are installed only after Arm. Quit before that is not
            // Locked, Arming, or FailingClosed, so it must not call the OS lock.
            Some(PipeCommand::Quit) => return false,
            None => {}
        }
    }
}

fn apply_simulated_environment(shared: &Shared) {
    #[cfg(feature = "simulated-physical")]
    {
        match std::env::var("SOFTLOCK_STUB_OS_LOCK").ok().as_deref() {
            Some("succeed") => shared.os_lock_stub.store(2, Ordering::Release),
            // This feature is the test build. A missing stub must not call
            // LockWorkStation; production builds do not compile this branch.
            _ => shared.os_lock_stub.store(1, Ordering::Release),
        }
        if std::env::var("SOFTLOCK_PANIC").ok().as_deref() == Some("after-arm") {
            shared.panic_window.store(true, Ordering::Release);
        }
        if let Ok(text) = std::env::var("SOFTLOCK_RUN_NONCE")
            && let Ok(raw) = text.parse::<u64>()
            && let Some(nonce) = crate::RunNonce::from_extra(raw)
        {
            crate::set_run_nonce(nonce);
        }
    }
    #[cfg(not(feature = "simulated-physical"))]
    {
        let _ = shared;
    }
}

fn start_passthrough(shared: &Shared, timeout_ms: u64) {
    let capped = timeout_ms.min(crate::PASSTHROUGH_MAX_MS);
    *shared
        .passthrough_deadline
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) =
        Some(Instant::now() + Duration::from_millis(capped));
    shared.passthrough_active.store(true, Ordering::Release);
    refresh_passthrough(shared);
}

fn stop_passthrough(shared: &Shared) {
    shared.passthrough_active.store(false, Ordering::Release);
    shared.passthrough_open.store(false, Ordering::Release);
    shared.pass_has_rect.store(false, Ordering::Release);
    *shared
        .passthrough_deadline
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = None;
    #[cfg(feature = "simulated-physical")]
    shared.test_cred_hwnd.store(0, Ordering::Release);
}

fn refresh_passthrough(shared: &Shared) {
    if !shared.passthrough_active.load(Ordering::Acquire) {
        shared.passthrough_open.store(false, Ordering::Release);
        shared.pass_has_rect.store(false, Ordering::Release);
        return;
    }
    let expired = shared
        .passthrough_deadline
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .is_none_or(|deadline| Instant::now() >= deadline);
    if expired {
        stop_passthrough(shared);
        return;
    }

    use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };

    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        shared.passthrough_open.store(false, Ordering::Release);
        shared.pass_has_rect.store(false, Ordering::Release);
        return;
    }

    let trusted = {
        #[cfg(feature = "simulated-physical")]
        let test_hwnd = shared.test_cred_hwnd.load(Ordering::Acquire);
        #[cfg(not(feature = "simulated-physical"))]
        let test_hwnd = 0isize;

        if test_hwnd != 0 {
            fg == HWND(test_hwnd as *mut std::ffi::c_void)
        } else {
            let mut pid = 0u32;
            unsafe {
                let _ = GetWindowThreadProcessId(fg, Some(&mut pid));
            }
            if pid == 0 {
                false
            } else if let Ok(handle) =
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
            {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                let ok = unsafe {
                    QueryFullProcessImageNameW(
                        handle,
                        PROCESS_NAME_WIN32,
                        windows::core::PWSTR(buf.as_mut_ptr()),
                        &mut len,
                    )
                }
                .is_ok();
                unsafe {
                    let _ = CloseHandle(handle);
                }
                if ok {
                    let path = String::from_utf16_lossy(&buf[..len as usize]);
                    let root =
                        std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
                    crate::is_trusted_credential_ui_path(&path, &root)
                } else {
                    false
                }
            } else {
                false
            }
        }
    };

    if trusted {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(fg, &mut rect) }.is_ok() {
            shared.pass_left.store(rect.left, Ordering::Release);
            shared.pass_top.store(rect.top, Ordering::Release);
            shared.pass_right.store(rect.right, Ordering::Release);
            shared.pass_bottom.store(rect.bottom, Ordering::Release);
            shared.pass_has_rect.store(true, Ordering::Release);
        } else {
            shared.pass_has_rect.store(false, Ordering::Release);
        }
        shared.passthrough_open.store(true, Ordering::Release);
    } else {
        shared.passthrough_open.store(false, Ordering::Release);
        shared.pass_has_rect.store(false, Ordering::Release);
    }
}

fn apply_arm_look(message: Option<String>, look: Option<LockScreenLook>) {
    match look {
        Some(mut look) => {
            if look.message.is_none() {
                look.message = message;
            }
            overlay::set_look(look);
        }
        None => {
            overlay::set_look(LockScreenLook {
                display: DisplayMode::Opaque,
                message,
                show_clock: true,
                ..LockScreenLook::default()
            });
        }
    }
}

fn parse_preview_args<I, S>(args: I) -> Option<(LockScreenLook, Option<u64>)>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut is_preview = false;
    let mut display_name = String::from("opaque");
    let mut dim_percent: u8 = 50;
    let mut show_clock = true;
    let mut clock_24h = true;
    let mut show_date = true;
    let mut show_unlock_hint = true;
    let mut background_color = softlock_core::DEFAULT_LOCK_BG_COLOR.to_string();
    let mut text_color = softlock_core::DEFAULT_LOCK_TEXT_COLOR.to_string();
    let mut text_opacity = softlock_core::DEFAULT_LOCK_TEXT_OPACITY;
    let mut message: Option<String> = None;
    let mut timeout_ms: Option<u64> = None;

    let mut iter = args.into_iter();
    while let Some(raw) = iter.next() {
        match raw.as_ref() {
            "--preview" => is_preview = true,
            "--display" => {
                if let Some(val) = iter.next() {
                    display_name = val.as_ref().to_ascii_lowercase();
                }
            }
            "--dim-percent" => {
                if let Some(val) = iter.next()
                    && let Ok(parsed) = val.as_ref().parse::<u8>()
                {
                    dim_percent = parsed.clamp(10, 90);
                }
            }
            "--show-clock" => {
                if let Some(val) = iter.next() {
                    show_clock = !matches!(val.as_ref(), "false" | "0" | "off");
                }
            }
            "--clock-24h" => {
                if let Some(val) = iter.next() {
                    clock_24h = !matches!(val.as_ref(), "false" | "0" | "off");
                }
            }
            "--show-date" => {
                if let Some(val) = iter.next() {
                    show_date = !matches!(val.as_ref(), "false" | "0" | "off");
                }
            }
            "--show-unlock-hint" => {
                if let Some(val) = iter.next() {
                    show_unlock_hint = !matches!(val.as_ref(), "false" | "0" | "off");
                }
            }
            "--bg-color" => {
                if let Some(val) = iter.next() {
                    background_color = val.as_ref().to_string();
                }
            }
            "--text-color" => {
                if let Some(val) = iter.next() {
                    text_color = val.as_ref().to_string();
                }
            }
            "--text-opacity" => {
                if let Some(val) = iter.next()
                    && let Ok(parsed) = val.as_ref().parse::<u8>()
                {
                    text_opacity = parsed.clamp(30, 100);
                }
            }
            "--message" => {
                if let Some(val) = iter.next() {
                    let text = val.as_ref();
                    if !text.is_empty() {
                        message = Some(text.to_string());
                    }
                }
            }
            "--timeout-ms" => {
                if let Some(val) = iter.next()
                    && let Ok(parsed) = val.as_ref().parse::<u64>()
                {
                    timeout_ms = Some(parsed);
                }
            }
            _ => {}
        }
    }

    if !is_preview {
        return None;
    }

    let display = match display_name.as_str() {
        "dimmed" => DisplayMode::Dimmed {
            percent: dim_percent,
        },
        "transparent" | "see-through" => DisplayMode::Transparent,
        _ => DisplayMode::Opaque,
    };

    Some((
        LockScreenLook {
            display,
            message,
            show_clock,
            clock_24h,
            show_date,
            show_unlock_hint,
            background_color,
            text_color,
            text_opacity,
        },
        timeout_ms,
    ))
}

fn maybe_run_preview() -> Option<i32> {
    let (look, timeout_ms) = parse_preview_args(std::env::args().skip(1))?;
    Some(overlay::run_preview(look, timeout_ms))
}

pub fn run_service_host() -> i32 {
    if let Some(code) = maybe_run_preview() {
        return code;
    }
    use std::os::windows::io::FromRawHandle;
    // The journal sign-in case asks this build to count injected keys as
    // physical. A release build does not accept the argument. The PIN itself
    // is injected by the liveness thread, which is the thread the hook sees.
    #[cfg(feature = "live-fail-closed")]
    arm_present_physical_arg(std::env::args().any(|arg| arg == "--present-physical"));

    let mut read_handle = None;
    let mut write_handle = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--read" => read_handle = args.next().and_then(|value| value.parse::<usize>().ok()),
            "--write" => write_handle = args.next().and_then(|value| value.parse::<usize>().ok()),
            _ => {}
        }
    }
    let (Some(read_handle), Some(write_handle)) = (read_handle, write_handle) else {
        eprintln!("usage: softlock-lockhost --service-host --read HANDLE --write HANDLE");
        return 2;
    };
    let mut read_file =
        unsafe { std::fs::File::from_raw_handle(read_handle as *mut std::ffi::c_void) };
    let write_file =
        unsafe { std::fs::File::from_raw_handle(write_handle as *mut std::ffi::c_void) };
    let mut welcome = match softlock_core::read_prefixed_frame(&mut read_file) {
        Ok(frame) => frame,
        Err(_) => return 1,
    };
    let nonce = match softlock_core::decode_service_frame(&welcome) {
        Ok(softlock_core::ServiceToHost::Welcome { nonce }) => nonce.to_nonce().ok(),
        _ => None,
    };
    welcome.fill(0);
    let Some(nonce) = nonce else {
        return 1;
    };
    let (report_tx, report_rx) = std::sync::mpsc::channel();
    let (command_tx, command_rx) = std::sync::mpsc::channel();
    let shared = Shared::new(Box::new(NeverGrant), None);
    shared.pipe_mode.store(true, Ordering::Release);
    *shared
        .reports
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = Some(report_tx);
    *shared
        .commands
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = Some(command_rx);
    thread::spawn(move || host_write_loop(write_file, report_rx, nonce));
    thread::spawn(move || host_read_loop(read_file, command_tx));
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    // A panic while unwinding can stall in a hook-thread join. Report the
    // guard down and exit before that unwind, so the service sees host-lost.
    let hook_shared = Arc::clone(&shared);
    std::panic::set_hook(Box::new(move |info| {
        host_panic_hook(&hook_shared, info);
    }));
    ui_main(Arc::clone(&shared), ready_tx);
    drop(ready_rx);
    shutdown(&shared);
    0
}

fn host_read_loop(mut file: std::fs::File, commands: std::sync::mpsc::Sender<PipeCommand>) {
    while let Ok(frame) = softlock_core::read_prefixed_frame(&mut file) {
        let command = match softlock_core::decode_service_frame(&frame) {
            Ok(softlock_core::ServiceToHost::Arm { message, look }) => {
                Some(PipeCommand::Arm { message, look })
            }
            Ok(softlock_core::ServiceToHost::Disarm) => Some(PipeCommand::Disarm),
            Ok(softlock_core::ServiceToHost::OsLock) => Some(PipeCommand::OsLock),
            Ok(softlock_core::ServiceToHost::Methods {
                pin,
                password,
                hello,
                order,
            }) => Some(PipeCommand::Methods {
                pin,
                password,
                hello,
                order,
            }),
            Ok(softlock_core::ServiceToHost::StartPassthrough { timeout_ms }) => {
                Some(PipeCommand::StartPassthrough { timeout_ms })
            }
            Ok(softlock_core::ServiceToHost::StopPassthrough) => Some(PipeCommand::StopPassthrough),
            Ok(softlock_core::ServiceToHost::PromptResult {
                backoff_ms,
                password_path,
                password_exhausted,
                ..
            }) => Some(PipeCommand::Backoff {
                ms: backoff_ms,
                password_path,
                password_exhausted,
            }),
            _ => None,
        };
        if let Some(command) = command
            && commands.send(command).is_err()
        {
            break;
        }
    }
    let _ = commands.send(PipeCommand::Quit);
}

fn host_write_loop(
    mut file: std::fs::File,
    reports: std::sync::mpsc::Receiver<PipeReport>,
    nonce: LaunchNonce,
) {
    use softlock_core::{
        host_guard_down_frame, host_heartbeat_frame, host_hello_frame, host_ready_frame,
        host_request_hello_frame, host_secret_frame, write_prefixed_frame,
    };
    let mut id = 1u64;
    if let Ok(mut frame) = host_hello_frame(id, &nonce) {
        let _ = write_prefixed_frame(&mut file, &frame);
        frame.fill(0);
    }
    while let Ok(report) = reports.recv() {
        id = id.saturating_add(1);
        let frame = match &report {
            PipeReport::Ready { monitors } => host_ready_frame(id, *monitors, &nonce).ok(),
            PipeReport::Heartbeat {
                seq,
                guard,
                overlay,
            } => host_heartbeat_frame(id, *seq, *guard, *overlay, &nonce).ok(),
            PipeReport::Secret { method, secret } => {
                let name = if *method == METHOD_PASSWORD {
                    MethodId::os_password()
                } else {
                    MethodId::softlock_pin()
                };
                host_secret_frame(id, name.as_str(), secret, &nonce).ok()
            }
            PipeReport::RequestHello => host_request_hello_frame(id, &nonce).ok(),
            PipeReport::GuardDown => host_guard_down_frame(id, &nonce).ok(),
        };
        if let Some(mut frame) = frame {
            let _ = write_prefixed_frame(&mut file, &frame);
            frame.fill(0);
        }
        drop(report);
    }
}

#[cfg(test)]
mod quit_guard {
    use softlock_core::{ArmStep, DisarmStep, FailReason, LockSource, LockState, PromptState};

    #[test]
    fn a_guarded_session_still_locks_when_the_service_quits() {
        let locked = LockState::Locked {
            source: LockSource::Tray,
            prompt: PromptState::Idle,
        };
        let arming = LockState::Arming {
            source: LockSource::App,
            step: ArmStep::Guard,
        };
        let failing = LockState::FailingClosed {
            reason: FailReason::HostExited,
        };
        assert!(super::service_quit_locks(&locked));
        assert!(super::service_quit_locks(&arming));
        assert!(super::service_quit_locks(&failing));
    }

    #[test]
    fn an_unguarded_session_does_not_lock_when_the_service_quits() {
        assert!(!super::service_quit_locks(&LockState::Unlocked));
        assert!(!super::service_quit_locks(&LockState::Unlocking {
            step: DisarmStep::DisarmGuard,
        }));
        assert!(!super::service_quit_locks(&LockState::OsLocked {
            after_fail: None,
        }));
        assert!(!super::service_quit_locks(&LockState::Recovering));
    }

    #[cfg(feature = "simulated-physical")]
    #[test]
    fn a_quit_while_unlocking_schedules_once_the_session_is_locked() {
        super::with_quit_hold(|| {
            let mut tried = false;
            let unlocking = LockState::Unlocking {
                step: DisarmStep::DisarmGuard,
            };
            assert!(!super::arm_quit_lock(&mut tried, &unlocking));
            assert!(!tried);
            assert_eq!(
                super::QUIT_OS.load(std::sync::atomic::Ordering::Acquire),
                super::QUIT_IDLE
            );
            let locked = LockState::Locked {
                source: LockSource::Tray,
                prompt: PromptState::Idle,
            };
            let held = super::failclosed::os_lock_held_count();
            assert!(super::arm_quit_lock(&mut tried, &locked));
            assert!(tried);
            assert_eq!(
                super::QUIT_OS.load(std::sync::atomic::Ordering::Acquire),
                super::QUIT_RUNNING
            );
            assert!(!super::arm_quit_lock(&mut tried, &locked));
            super::failclosed::wait_until_os_lock_held(held);
            super::failclosed::block_os_lock_for_test(false);
            super::failclosed::wait_for_os_lock_signal(super::take_quit_os_lock);
        });
    }
}

#[cfg(all(test, feature = "simulated-physical"))]
fn with_quit_hold(body: impl FnOnce()) {
    let _order = QUIT_TEST
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    struct Release;
    impl Drop for Release {
        fn drop(&mut self) {
            failclosed::release_os_lock_for_test(|| {
                QUIT_OS.load(Ordering::Acquire) == QUIT_RUNNING
            });
        }
    }
    let _release = Release;
    QUIT_OS.store(QUIT_IDLE, std::sync::atomic::Ordering::Release);
    failclosed::block_os_lock_for_test(true);
    body();
}

#[cfg(all(test, feature = "simulated-physical"))]
mod quit_thread {
    use super::{QUIT_OS, QUIT_RUNNING, schedule_quit_os_lock, take_quit_os_lock, with_quit_hold};
    use crate::real_lock::RealLock;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    #[test]
    fn quit_os_lock_returns_before_the_call_finishes() {
        with_quit_hold(|| {
            let held = super::failclosed::os_lock_held_count();
            let started = Instant::now();
            schedule_quit_os_lock();
            let queued = started.elapsed();
            assert!(
                queued < Duration::from_millis(200),
                "scheduling the quit lock blocked the caller for {} ms",
                queued.as_millis()
            );
            assert_eq!(QUIT_OS.load(Ordering::Acquire), QUIT_RUNNING);
            super::failclosed::wait_until_os_lock_held(held);
            assert_eq!(
                QUIT_OS.load(Ordering::Acquire),
                QUIT_RUNNING,
                "the OS lock finished on the caller instead of staying on the worker"
            );
            super::failclosed::block_os_lock_for_test(false);
            let result = super::failclosed::wait_for_os_lock_signal(take_quit_os_lock);
            assert_eq!(result, RealLock::Unavailable);
        });
    }
}

#[cfg(all(test, feature = "live-fail-closed"))]
mod present_hook {
    use crate::classify::{HookInput, InputClass, classify};

    #[test]
    fn present_physical_and_the_pin_note_stay_off_when_the_runner_gate_is_shut() {
        let path = std::env::temp_dir().join(format!("sl-note-pin-{}", std::process::id()));
        let _ = std::fs::remove_file(path.with_extension("result"));
        unsafe { std::env::set_var("SOFTLOCK_TYPE_PIN", &path) };
        crate::classify::deny_test_hooks(true);
        super::arm_present_physical_arg(true);
        super::note_test_pin(6);
        let class = classify(HookInput {
            injected: true,
            extra_info: 0x5048_5953_5049_4E31,
        });
        crate::classify::deny_test_hooks(false);
        unsafe { std::env::remove_var("SOFTLOCK_TYPE_PIN") };
        assert_eq!(class, InputClass::Injected);
        assert!(
            !path.with_extension("result").exists(),
            "the PIN length was written with the runner gate shut"
        );
    }
}
