//! Low-level keyboard and mouse hooks. The callback does no allocation and
//! does not log. A swallowed move only stores an atomic: the cursor has
//! already moved by the time `WH_MOUSE_LL` runs, and the window thread puts
//! it back. An injected move reads the cursor once, after the event is
//! delivered, so that undo has the position it actually landed on. Liveness
//! is a marker this process injects, not a guess that Windows will remove a
//! slow hook.
//!
//! A split token on client Windows is ticket 06. The input-hook finding
//! measured Server images only: the console token there is already high
//! integrity and has no linked token. This dev launch installs the hooks in
//! the calling process. Ticket 13 is the SYSTEM-in-session launch.

use std::cell::Cell;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HMODULE, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSEEVENTF_MOVE,
    MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_F24,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetCursorPos, GetMessageW, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_UP,
    LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    SetCursorPos, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUIT,
    WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::classify::{HookInput, InputClass, classify};

use super::queue::{KIND_CLICK, KIND_KEY, KIND_WHEEL, RawEvent};
use super::session::{SESSION, Shared};

/// `dwExtraInfo` on the no-op keyboard liveness marker. Not the simulated-physical nonce.
const LIVENESS_EXTRA: u64 = 0x50F7_10C5_A11E_0001;
/// 32-bit `dwExtraInfo` on the no-op mouse liveness marker (`WH_MOUSE_LL` delivers low 32 bits).
const MOUSE_LIVENESS_EXTRA: u32 = 0x50F7_A11E;
const LIVENESS_PERIOD: Duration = Duration::from_millis(250);
/// Our own deadline after the marker is injected. This is not a Windows
/// hook-removal budget.
const LIVENESS_DEADLINE: Duration = Duration::from_millis(750);

pub(crate) fn install(shared: &Arc<Shared>) -> Result<(), softlock_core::GuardError> {
    SESSION.store(
        Arc::as_ptr(shared).cast_mut(),
        std::sync::atomic::Ordering::Release,
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let worker_shared = Arc::clone(shared);
    let worker = thread::Builder::new()
        .name("lock-host-hook".to_string())
        .spawn(move || hook_thread(worker_shared, tx))
        .expect("lock host hook thread");
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(thread_id)) => {
            shared
                .hook_thread_id
                .store(thread_id, std::sync::atomic::Ordering::Release);
            *shared
                .hook
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()) = Some(worker);
            Ok(())
        }
        Ok(Err(())) => {
            let _ = worker.join();
            SESSION.store(std::ptr::null_mut(), std::sync::atomic::Ordering::Release);
            Err(softlock_core::GuardError::Failed)
        }
        Err(_) => {
            shared
                .stop
                .store(true, std::sync::atomic::Ordering::Release);
            let _ = worker.join();
            SESSION.store(std::ptr::null_mut(), std::sync::atomic::Ordering::Release);
            Err(softlock_core::GuardError::Failed)
        }
    }
}

pub(crate) fn remove(shared: &Shared) {
    shared
        .stop
        .store(true, std::sync::atomic::Ordering::Release);
    // A panic hook running on this thread must not join it. Joining the
    // liveness thread from here can also stall: that thread's SendInput waits
    // for this hook to return.
    let on_hook_thread = current_thread_is_hook(shared);
    if let Some(liveness) = shared
        .liveness
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .take()
    {
        join_or_detach(liveness, on_hook_thread);
    }
    let thread_id = shared
        .hook_thread_id
        .load(std::sync::atomic::Ordering::Acquire);
    if thread_id != 0 {
        unsafe {
            let _ = PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
    if let Some(hook) = shared
        .hook
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .take()
    {
        join_or_detach(hook, on_hook_thread);
    }
    if !on_hook_thread {
        shared
            .hook_thread_id
            .store(0, std::sync::atomic::Ordering::Release);
    }
    SESSION.store(std::ptr::null_mut(), std::sync::atomic::Ordering::Release);
    restore_system_cursor();
}

/// Un-vanishes the Windows mouse cursor after unhooking without touching or
/// resetting any user cursor theme, size, or color settings.
fn restore_system_cursor() {
    let wake = [
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 1,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: -1,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
    ];
    unsafe {
        let _ = SendInput(&wake, std::mem::size_of::<INPUT>() as i32);
    }
}

pub(crate) fn current_thread_is_hook(shared: &Shared) -> bool {
    let thread_id = shared
        .hook_thread_id
        .load(std::sync::atomic::Ordering::Acquire);
    thread_id != 0 && thread_id == unsafe { GetCurrentThreadId() }
}

/// `detach` is set when the caller is the hook thread. Dropping the handle
/// detaches instead of waiting. Joining the current thread would wait forever.
fn join_or_detach(handle: thread::JoinHandle<()>, detach: bool) {
    if detach || handle.thread().id() == thread::current().id() {
        drop(handle);
        return;
    }
    let _ = handle.join();
}

pub(crate) fn liveness(shared: Arc<Shared>) {
    let on_panic = Arc::clone(&shared);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        liveness_loop(shared);
    }));
    if panicked.is_err() {
        super::session::worker_panic(&on_panic);
    }
}

fn liveness_loop(shared: Arc<Shared>) {
    let mut seen = shared.last_event.load(std::sync::atomic::Ordering::Acquire);
    while !shared.stop.load(std::sync::atomic::Ordering::Acquire) {
        #[cfg(feature = "live-fail-closed")]
        maybe_type_test_pin();
        if !sleep_until(LIVENESS_PERIOD, &shared) {
            return;
        }
        let now = shared.last_event.load(std::sync::atomic::Ordering::Acquire);
        if now != seen {
            seen = now;
            continue;
        }
        let before_key = shared
            .marker_seen
            .load(std::sync::atomic::Ordering::Acquire);
        let before_mouse = shared
            .mouse_marker_seen
            .load(std::sync::atomic::Ordering::Acquire);
        inject_marker();
        inject_mouse_marker();
        let deadline = Instant::now() + LIVENESS_DEADLINE;
        let mut observed = false;
        while Instant::now() < deadline {
            if shared.stop.load(std::sync::atomic::Ordering::Acquire) {
                return;
            }
            let key_ok = shared
                .marker_seen
                .load(std::sync::atomic::Ordering::Acquire)
                != before_key;
            let mouse_ok = shared
                .mouse_marker_seen
                .load(std::sync::atomic::Ordering::Acquire)
                != before_mouse;
            if key_ok && mouse_ok {
                observed = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !observed {
            shared
                .fail
                .store(true, std::sync::atomic::Ordering::Release);
            return;
        }
        seen = shared.last_event.load(std::sync::atomic::Ordering::Acquire);
    }
}

fn sleep_until(total: Duration, shared: &Shared) -> bool {
    let started = Instant::now();
    while started.elapsed() < total {
        if shared.stop.load(std::sync::atomic::Ordering::Acquire) {
            return false;
        }
        if shared
            .panic_liveness
            .load(std::sync::atomic::Ordering::Acquire)
        {
            panic!("lock host liveness thread");
        }
        thread::sleep(Duration::from_millis(10));
    }
    !shared.stop.load(std::sync::atomic::Ordering::Acquire)
}

#[cfg(feature = "live-fail-closed")]
fn maybe_type_test_pin() {
    // The journal sign-in case drops this file once the second lock is up.
    // SendInput from the test process does not reach this hook. This thread
    // already injects the liveness key, and the hook sees that, so the PIN
    // is injected from here too. A release build does not compile this, and
    // a live-fail-closed build still refuses it unless the runner gate passes.
    if !crate::classify::runner_gate() {
        return;
    }
    let Ok(path) = std::env::var("SOFTLOCK_TYPE_PIN") else {
        return;
    };
    if path.is_empty() || !std::path::Path::new(&path).is_file() {
        return;
    }
    let _ = std::fs::remove_file(&path);
    let mut keys = vec![0x7Cu16];
    keys.extend(b"135742".iter().copied().map(u16::from));
    keys.push(0x0D);
    for vk in keys {
        let inputs = [test_pin_key(vk, false), test_pin_key(vk, true)];
        unsafe {
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
        thread::sleep(Duration::from_millis(80));
    }
}

#[cfg(feature = "live-fail-closed")]
fn test_pin_key(virtual_key: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(virtual_key),
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: 0x5048_5953_5049_4E31usize,
            },
        },
    }
}

fn inject_marker() {
    let inputs = [key_event(VK_F24.0, false), key_event(VK_F24.0, true)];
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn inject_mouse_marker() {
    // Windows drops relative MOUSEEVENTF_MOVE with dx == 0 && dy == 0 before
    // WH_MOUSE_LL runs. A 1-pixel alternating delta always reaches WH_MOUSE_LL,
    // which matches MOUSE_LIVENESS_EXTRA and swallows it before the cursor moves.
    static TOGGLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let dx = if TOGGLE.fetch_xor(true, std::sync::atomic::Ordering::Relaxed) {
        -1
    } else {
        1
    };
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy: 0,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: MOUSE_LIVENESS_EXTRA as usize,
            },
        },
    };
    unsafe {
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

fn key_event(virtual_key: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(virtual_key),
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: LIVENESS_EXTRA as usize,
            },
        },
    }
}

fn hook_thread(shared: Arc<Shared>, ready: std::sync::mpsc::Sender<Result<u32, ()>>) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    }
    let keyboard = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_proc),
            Some(module_instance()),
            0,
        )
    };
    let keyboard = match keyboard {
        Ok(hook) => hook,
        Err(_) => {
            let _ = ready.send(Err(()));
            return;
        }
    };
    let mouse =
        unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(module_instance()), 0) };
    let mouse = match mouse {
        Ok(hook) => hook,
        Err(_) => {
            unsafe {
                let _ = UnhookWindowsHookEx(keyboard);
            }
            let _ = ready.send(Err(()));
            return;
        }
    };
    let mut message = MSG::default();
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
    }
    if let Some((x, y)) = cursor_now() {
        note_allowed_cursor(&shared, x, y);
    }
    let thread_id = unsafe { GetCurrentThreadId() };
    let _ = ready.send(Ok(thread_id));
    // Keep the arc alive for the callbacks, which load the raw pointer.
    let keep = shared;
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        loop {
            let status = unsafe { GetMessageW(&mut message, None, 0, 0) };
            if status.0 == 0 || status.0 == -1 {
                break;
            }
            if keep.panic_hook.load(std::sync::atomic::Ordering::Acquire) {
                panic!("lock host hook thread");
            }
        }
    }));
    if panicked.is_err() {
        // OS lock first, then the hooks come down below. A hook thread that
        // has already panicked is not blocking input.
        super::session::worker_panic(&keep);
    }
    unsafe {
        let _ = UnhookWindowsHookEx(keyboard);
        let _ = UnhookWindowsHookEx(mouse);
    }
    // `remove` skips this store when it is already running on this thread.
    // The id stays set until the hooks are actually gone.
    keep.hook_thread_id
        .store(0, std::sync::atomic::Ordering::Release);
}

/// A panic inside either callback is caught here. Unwinding out of
/// `extern "system"` would abort the process and skip the OS lock. The catch
/// includes the poisoned path. That path only stores two atomics, so it does
/// not allocate and does not panic. The window thread tries the OS lock
/// first and drops these hooks only when that lock is unavailable.
unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    catch_hook(|| unsafe { keyboard_event(code, wparam, lparam) })
}

thread_local! {
    static IN_HOOK_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn in_hook_callback() -> bool {
    IN_HOOK_CALLBACK.with(|flag| flag.get())
}

fn catch_hook(run: impl FnOnce() -> LRESULT) -> LRESULT {
    IN_HOOK_CALLBACK.with(|flag| flag.set(true));
    let outer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
            Ok(result) => result,
            Err(payload) => {
                // Dropping the payload can panic. That second panic stays
                // inside `outer` and must not leave this function.
                drop(payload);
                poisoned_hook()
            }
        }
    }));
    IN_HOOK_CALLBACK.with(|flag| flag.set(false));
    match outer {
        Ok(result) => result,
        Err(payload) => {
            std::mem::forget(payload);
            poisoned_hook()
        }
    }
}

fn poisoned_hook() -> LRESULT {
    if let Some(shared) = session_ptr() {
        shared
            .hook_poisoned
            .store(true, std::sync::atomic::Ordering::Release);
        shared
            .fail
            .store(true, std::sync::atomic::Ordering::Release);
    }
    LRESULT(1)
}

unsafe fn keyboard_event(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code < 0 {
            return CallNextHookEx(None, code, wparam, lparam);
        }
        let Some(shared) = session_ptr() else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        #[cfg(feature = "simulated-physical")]
        if shared
            .panic_in_callback
            .load(std::sync::atomic::Ordering::Acquire)
        {
            panic!("lock host hook callback");
        }
        let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        shared
            .last_event
            .fetch_add(1, std::sync::atomic::Ordering::Release);
        let extra = info.dwExtraInfo as u64;
        let vk = info.vkCode as u16;
        if vk == VK_F24.0 && extra == LIVENESS_EXTRA {
            // A test can stop the hook from counting the marker. The key is
            // still swallowed, so the miss is "the hook did not see it".
            if !shared
                .ignore_liveness_marker
                .load(std::sync::atomic::Ordering::Acquire)
            {
                shared
                    .marker_seen
                    .fetch_add(1, std::sync::atomic::Ordering::Release);
            }
            return LRESULT(1);
        }
        #[cfg(feature = "simulated-physical")]
        if shared
            .panic_callback_on_f13
            .load(std::sync::atomic::Ordering::Acquire)
            && vk == 0x7C
        {
            panic!("lock host hook callback");
        }
        if crate::classify::swallowed_even_if_injected(vk) {
            return LRESULT(1);
        }
        let injected = info.flags.contains(LLKHF_INJECTED);
        if !blocks(injected, extra) {
            return CallNextHookEx(None, code, wparam, lparam);
        }
        note_physical(shared);
        let down = !info.flags.contains(LLKHF_UP)
            && (wparam.0 == WM_KEYDOWN as usize || wparam.0 == WM_SYSKEYDOWN as usize);
        if vk == 0x10 || vk == 0xA0 || vk == 0xA1 {
            shared
                .shift_down
                .store(down, std::sync::atomic::Ordering::Release);
            // Always forward key-up so Windows never gets stuck thinking Shift
            // is held after locking via a shortcut.
            if !down
                || shared
                    .passthrough_open
                    .load(std::sync::atomic::Ordering::Acquire)
            {
                return CallNextHookEx(None, code, wparam, lparam);
            }
            return LRESULT(1);
        }
        if vk == 0x11 || vk == 0xA2 || vk == 0xA3 {
            shared
                .ctrl_down
                .store(down, std::sync::atomic::Ordering::Release);
            if !down
                || shared
                    .passthrough_open
                    .load(std::sync::atomic::Ordering::Acquire)
            {
                return CallNextHookEx(None, code, wparam, lparam);
            }
            return LRESULT(1);
        }
        if vk == 0x12 || vk == 0xA4 || vk == 0xA5 {
            shared
                .alt_down
                .store(down, std::sync::atomic::Ordering::Release);
            // Always forward Alt key-up so Windows never gets stuck thinking Alt
            // is held after locking with Ctrl+Alt+Shift+L, but NEVER forward Alt
            // key-down (even during passthrough) so Alt+Tab / Alt+F4 / Alt+Esc
            // can never trigger.
            if !down {
                return CallNextHookEx(None, code, wparam, lparam);
            }
            return LRESULT(1);
        }
        if shared
            .passthrough_open
            .load(std::sync::atomic::Ordering::Acquire)
        {
            let shift = shared.shift_down.load(std::sync::atomic::Ordering::Acquire);
            let ctrl = shared.ctrl_down.load(std::sync::atomic::Ordering::Acquire);
            let os_alt = (windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x12)
                as u16)
                & 0x8000
                != 0;
            let alt = shared.alt_down.load(std::sync::atomic::Ordering::Acquire) || os_alt;
            if crate::passthrough_allows_key(true, true, false, vk, ctrl, alt, shift) {
                return CallNextHookEx(None, code, wparam, lparam);
            }
            return LRESULT(1);
        }
        if vk == 0x14 {
            if down {
                let caps = shared.caps_lock.load(std::sync::atomic::Ordering::Acquire);
                shared
                    .caps_lock
                    .store(!caps, std::sync::atomic::Ordering::Release);
            }
            return LRESULT(1);
        }
        if down {
            let shift = u8::from(shared.shift_down.load(std::sync::atomic::Ordering::Acquire));
            let ctrl = u8::from(shared.ctrl_down.load(std::sync::atomic::Ordering::Acquire));
            let alt = u8::from(shared.alt_down.load(std::sync::atomic::Ordering::Acquire));
            let caps = u8::from(shared.caps_lock.load(std::sync::atomic::Ordering::Acquire));
            let mods = shift | (ctrl << 1) | (alt << 2) | (caps << 3);
            shared
                .wake
                .fetch_add(1, std::sync::atomic::Ordering::Release);
            shared.queue.push(RawEvent {
                kind: KIND_KEY,
                vk,
                scan: info.scanCode as u16,
                mods,
            });
        }
        LRESULT(1)
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    catch_hook(|| unsafe { mouse_event(code, wparam, lparam) })
}

unsafe fn mouse_event(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code < 0 {
            return CallNextHookEx(None, code, wparam, lparam);
        }
        let Some(shared) = session_ptr() else {
            return CallNextHookEx(None, code, wparam, lparam);
        };
        #[cfg(feature = "simulated-physical")]
        if shared
            .panic_in_callback
            .load(std::sync::atomic::Ordering::Acquire)
        {
            panic!("lock host hook callback");
        }
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let message = wparam.0 as u32;
        let injected = info.flags & LLMHF_INJECTED != 0;
        if injected && message == WM_MOUSEMOVE && (info.dwExtraInfo as u32) == MOUSE_LIVENESS_EXTRA
        {
            #[cfg(feature = "simulated-physical")]
            let ignore = shared
                .ignore_liveness_marker
                .load(std::sync::atomic::Ordering::Acquire);
            #[cfg(not(feature = "simulated-physical"))]
            let ignore = false;
            if !ignore {
                shared
                    .mouse_marker_seen
                    .fetch_add(1, std::sync::atomic::Ordering::Release);
            }
            return LRESULT(1);
        }
        shared
            .last_event
            .fetch_add(1, std::sync::atomic::Ordering::Release);
        let extra = mouse_extra(info, injected);
        if !blocks(injected, extra) {
            let forwarded = CallNextHookEx(None, code, wparam, lparam);
            // Injected moves are allowed to move the cursor. Remember where
            // this event put it so a later swallowed move can be undone.
            if message == WM_MOUSEMOVE {
                note_allowed_cursor(shared, info.pt.x, info.pt.y);
            }
            return forwarded;
        }
        note_physical(shared);
        if shared
            .passthrough_open
            .load(std::sync::atomic::Ordering::Acquire)
            && shared
                .pass_has_rect
                .load(std::sync::atomic::Ordering::Acquire)
        {
            if message == WM_MOUSEMOVE {
                note_allowed_cursor(shared, info.pt.x, info.pt.y);
                return CallNextHookEx(None, code, wparam, lparam);
            }
            let rect = (
                shared.pass_left.load(std::sync::atomic::Ordering::Acquire),
                shared.pass_top.load(std::sync::atomic::Ordering::Acquire),
                shared.pass_right.load(std::sync::atomic::Ordering::Acquire),
                shared
                    .pass_bottom
                    .load(std::sync::atomic::Ordering::Acquire),
            );
            if crate::passthrough_allows_mouse(true, true, false, info.pt.x, info.pt.y, Some(rect))
            {
                return CallNextHookEx(None, code, wparam, lparam);
            }
        }
        // The cursor has already moved by the time this hook runs. Ask the
        // window thread to put it back. The callback itself does not call
        // out to user32.
        if message == WM_MOUSEMOVE {
            let generation = shared.cursor_gen.load(std::sync::atomic::Ordering::Acquire);
            if generation != 0 {
                shared
                    .snap_gen
                    .store(generation, std::sync::atomic::Ordering::Release);
            }
        } else if message == WM_LBUTTONDOWN
            || message == WM_RBUTTONDOWN
            || message == WM_MBUTTONDOWN
            || message == WM_XBUTTONDOWN
        {
            shared
                .wake
                .fetch_add(1, std::sync::atomic::Ordering::Release);
            shared.queue.push(RawEvent {
                kind: KIND_CLICK,
                vk: 0,
                scan: 0,
                mods: 0,
            });
        } else if message == WM_MOUSEWHEEL || message == WM_MOUSEHWHEEL {
            shared
                .wake
                .fetch_add(1, std::sync::atomic::Ordering::Release);
            shared.queue.push(RawEvent {
                kind: KIND_WHEEL,
                vk: 0,
                scan: 0,
                mods: 0,
            });
        }
        LRESULT(1)
    }
}

fn blocks(injected: bool, extra_info: u64) -> bool {
    !matches!(
        classify(HookInput {
            injected,
            extra_info,
        }),
        InputClass::Injected
    )
}

/// `dwExtraInfo` from a mouse hook.
///
/// `WH_KEYBOARD_LL` delivers all 64 bits. `WH_MOUSE_LL` delivers the low 32
/// and zeroes the high half. A value equal to the low half of this run's
/// nonce is that nonce. Zero is never a nonce, so an untagged injected event
/// still passes.
fn mouse_extra(info: &MSLLHOOKSTRUCT, injected: bool) -> u64 {
    let reported = info.dwExtraInfo as u64;
    if blocks(injected, reported) {
        return reported;
    }
    #[cfg(all(feature = "dev-launch", feature = "simulated-physical"))]
    {
        let nonce = crate::classify::current_run_nonce();
        let low = nonce & 0xFFFF_FFFF;
        if injected && low != 0 && reported == low {
            return nonce;
        }
    }
    reported
}

fn note_allowed_cursor(shared: &Shared, x: i32, y: i32) {
    shared
        .cursor_x
        .store(x, std::sync::atomic::Ordering::Release);
    shared
        .cursor_y
        .store(y, std::sync::atomic::Ordering::Release);
    shared
        .cursor_gen
        .fetch_add(1, std::sync::atomic::Ordering::Release);
}

fn cursor_now() -> Option<(i32, i32)> {
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point).ok()? };
    Some((point.x, point.y))
}

/// Put the cursor back after a swallowed move. Runs on the window thread.
pub(crate) fn restore_cursor(shared: &Shared) {
    let snap = shared.snap_gen.load(std::sync::atomic::Ordering::Acquire);
    let generation = shared.cursor_gen.load(std::sync::atomic::Ordering::Acquire);
    if snap == 0 || snap != generation {
        return;
    }
    let x = shared.cursor_x.load(std::sync::atomic::Ordering::Acquire);
    let y = shared.cursor_y.load(std::sync::atomic::Ordering::Acquire);
    unsafe {
        let _ = SetCursorPos(x, y);
    }
}

fn note_physical(shared: &Shared) {
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    shared
        .last_physical_ms
        .store(now, std::sync::atomic::Ordering::Release);
    shared
        .saw_physical
        .store(true, std::sync::atomic::Ordering::Release);
}

pub(crate) fn session_ptr() -> Option<&'static Shared> {
    let pointer = SESSION.load(std::sync::atomic::Ordering::Acquire);
    if pointer.is_null() {
        None
    } else {
        Some(unsafe { &*pointer })
    }
}

fn module_instance() -> HINSTANCE {
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }.unwrap_or(HMODULE::default());
    HINSTANCE(module.0)
}

#[cfg(all(test, feature = "live-fail-closed"))]
mod pin_hook {
    #[test]
    fn the_test_pin_is_not_typed_when_the_runner_gate_is_shut() {
        let path = std::env::temp_dir().join(format!("sl-type-pin-{}", std::process::id()));
        std::fs::write(&path, b"1").expect("pin file");
        unsafe { std::env::set_var("SOFTLOCK_TYPE_PIN", &path) };
        crate::classify::deny_test_hooks(true);
        super::maybe_type_test_pin();
        crate::classify::deny_test_hooks(false);
        assert!(
            path.is_file(),
            "the liveness thread typed the PIN with the runner gate shut"
        );
        let _ = std::fs::remove_file(&path);
        unsafe { std::env::remove_var("SOFTLOCK_TYPE_PIN") };
    }
}
