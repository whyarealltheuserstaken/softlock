//! Platform the Service's controller drives.
//!
//! Arming the real Lock Host is optional. Unit tests leave it unset, so the
//! state machine reaches Locked without a desktop. The Windows server installs
//! a wait that returns only after the Lock Host reports ready.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use softlock_core::{
    AwakeGuard, AwakeRequest, Credentials, DiskEncryption, EncryptionStatus, GuardError,
    GuardHealth, HardenError, Hardening, HardeningPlan, InputGuard, Journal, JournalEntry,
    LockScreenLook, OsLockError, Overlay, OverlayError, OverlayHealth, PassthroughTarget,
    PhysicalInputSink, PolicySetting, PolicySettings, Power, PowerCaps, PowerError, PromptView,
    Secret, SessionControl, SessionEvent, SessionId, UserId, Verdict,
};

/// How [`SessionControl::os_lock`] behaves.
///
/// `Succeeds` reports the lock as held and does not call the operating
/// system. Seam 2 uses that. `System` asks the Lock Host to call
/// `LockWorkStation` and, if that is not confirmed, disconnects the console
/// session. `Fails` is the stub and every test where the OS lock is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsLock {
    Fails,
    Succeeds,
    System,
}

pub struct ServicePlatform {
    os_lock: OsLock,
    guard: GuardHealth,
    overlay: OverlayHealth,
    arm: Option<ArmWait>,
    #[cfg(windows)]
    settings: Option<crate::settings::SettingsEngine>,
    #[cfg(windows)]
    settings_required: bool,
    #[cfg(windows)]
    power_request: Option<WindowsPowerRequest>,
}

#[cfg(windows)]
const GUID_SYSTEM_BUTTON_SUBGROUP: windows::core::GUID =
    windows::core::GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
#[cfg(windows)]
const GUID_LIDCLOSE_ACTION: windows::core::GUID =
    windows::core::GUID::from_u128(0x5ca83367_6e45_459f_a27b_476b1d01c936);

#[cfg(windows)]
struct LidActionGuard {
    scheme: windows::core::GUID,
    prev_ac: u32,
    prev_dc: u32,
}

#[cfg(windows)]
impl LidActionGuard {
    fn restore_file_path() -> std::path::PathBuf {
        crate::authority::service_data_directory().join("lid-restore.txt")
    }

    fn acquire() -> Option<Self> {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        use windows::Win32::System::Power::{
            PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex,
            PowerSetActiveScheme, PowerWriteACValueIndex, PowerWriteDCValueIndex,
        };

        let mut scheme_ptr: *mut windows::core::GUID = core::ptr::null_mut();
        let err = unsafe { PowerGetActiveScheme(None, &mut scheme_ptr) };
        if err.0 != 0 || scheme_ptr.is_null() {
            return None;
        }
        let scheme = unsafe { *scheme_ptr };
        unsafe {
            let _ = LocalFree(Some(HLOCAL(scheme_ptr as *mut core::ffi::c_void)));
        }

        let mut prev_ac: u32 = 1;
        let mut prev_dc: u32 = 1;
        let ac_ok = unsafe {
            PowerReadACValueIndex(
                None,
                Some(&scheme),
                Some(&GUID_SYSTEM_BUTTON_SUBGROUP),
                Some(&GUID_LIDCLOSE_ACTION),
                &mut prev_ac,
            )
            .0 == 0
        };
        let dc_ok = unsafe {
            PowerReadDCValueIndex(
                None,
                Some(&scheme),
                Some(&GUID_SYSTEM_BUTTON_SUBGROUP),
                Some(&GUID_LIDCLOSE_ACTION),
                &mut prev_dc,
            ) == 0
        };
        if !ac_ok && !dc_ok {
            return None;
        }
        // Only change if AC or DC lid action is not already "Do nothing" (0).
        if prev_ac == 0 && prev_dc == 0 {
            return None;
        }

        // Persist original values before modifying so a sudden power loss
        // restores the user's lid-close setting on next service boot.
        let restore_path = Self::restore_file_path();
        if !restore_path.exists() {
            let payload = format!("{:032x},{prev_ac},{prev_dc}", scheme.to_u128());
            let _ = std::fs::write(&restore_path, payload);
        }

        unsafe {
            let _ = PowerWriteACValueIndex(
                None,
                &scheme,
                Some(&GUID_SYSTEM_BUTTON_SUBGROUP),
                Some(&GUID_LIDCLOSE_ACTION),
                0,
            );
            let _ = PowerWriteDCValueIndex(
                None,
                &scheme,
                Some(&GUID_SYSTEM_BUTTON_SUBGROUP),
                Some(&GUID_LIDCLOSE_ACTION),
                0,
            );
            let _ = PowerSetActiveScheme(None, Some(&scheme));
        }
        Some(Self {
            scheme,
            prev_ac,
            prev_dc,
        })
    }

    fn apply_restore(scheme: windows::core::GUID, prev_ac: u32, prev_dc: u32) {
        use windows::Win32::System::Power::{
            PowerSetActiveScheme, PowerWriteACValueIndex, PowerWriteDCValueIndex,
        };
        unsafe {
            let _ = PowerWriteACValueIndex(
                None,
                &scheme,
                Some(&GUID_SYSTEM_BUTTON_SUBGROUP),
                Some(&GUID_LIDCLOSE_ACTION),
                prev_ac,
            );
            let _ = PowerWriteDCValueIndex(
                None,
                &scheme,
                Some(&GUID_SYSTEM_BUTTON_SUBGROUP),
                Some(&GUID_LIDCLOSE_ACTION),
                prev_dc,
            );
            let _ = PowerSetActiveScheme(None, Some(&scheme));
        }
    }
}

#[cfg(windows)]
impl Drop for LidActionGuard {
    fn drop(&mut self) {
        Self::apply_restore(self.scheme, self.prev_ac, self.prev_dc);
        let _ = std::fs::remove_file(Self::restore_file_path());
    }
}

/// Restores any leftover lid-close override persisted before a power loss.
#[cfg(windows)]
pub fn restore_leftover_lid_action() {
    let path = LidActionGuard::restore_file_path();
    let Ok(meta) = std::fs::symlink_metadata(&path) else {
        return;
    };
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return;
    }
    if let Ok(text) = std::fs::read_to_string(&path) {
        let mut parts = text.trim().split(',');
        if let (Some(guid_hex), Some(ac_s), Some(dc_s)) = (parts.next(), parts.next(), parts.next())
            && let (Ok(raw), Ok(ac), Ok(dc)) = (
                u128::from_str_radix(guid_hex, 16),
                ac_s.parse::<u32>(),
                dc_s.parse::<u32>(),
            )
        {
            LidActionGuard::apply_restore(windows::core::GUID::from_u128(raw), ac, dc);
        }
    }
    let _ = std::fs::remove_file(&path);
}

#[cfg(windows)]
struct WindowsPowerRequest {
    handle: windows::Win32::Foundation::HANDLE,
    display: bool,
    _lid_guard: Option<LidActionGuard>,
}

#[cfg(windows)]
unsafe impl Send for WindowsPowerRequest {}

#[cfg(windows)]
impl WindowsPowerRequest {
    fn acquire(display: bool) -> Option<Self> {
        use windows::Win32::System::Power::{
            PowerCreateRequest, PowerRequestAwayModeRequired, PowerRequestDisplayRequired,
            PowerRequestExecutionRequired, PowerRequestSystemRequired, PowerSetRequest,
        };
        use windows::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
        use windows::Win32::System::Threading::{
            POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
        };
        use windows::core::PWSTR;

        let mut reason: Vec<u16> = format!(
            "{} is keeping this computer awake and online while locked",
            softlock_core::PRODUCT_DISPLAY_NAME
        )
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: PWSTR(reason.as_mut_ptr()),
            },
        };
        let handle = unsafe { PowerCreateRequest(&context) }.ok()?;
        unsafe {
            let _ = PowerSetRequest(handle, PowerRequestSystemRequired);
            // ExecutionRequired prevents Modern Standby (S0ix) from suspending
            // background agents and dropping WiFi while locked.
            let _ = PowerSetRequest(handle, PowerRequestExecutionRequired);
            // AwayModeRequired keeps the system awake and in the lock overlay
            // (instead of sleeping to the OS lock screen) when the lid closes.
            let _ = PowerSetRequest(handle, PowerRequestAwayModeRequired);
            if display {
                let _ = PowerSetRequest(handle, PowerRequestDisplayRequired);
            }
        }
        let lid_guard = LidActionGuard::acquire();
        Some(Self {
            handle,
            display,
            _lid_guard: lid_guard,
        })
    }
}

#[cfg(windows)]
impl Drop for WindowsPowerRequest {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Power::{
            PowerClearRequest, PowerRequestAwayModeRequired, PowerRequestDisplayRequired,
            PowerRequestExecutionRequired, PowerRequestSystemRequired,
        };
        unsafe {
            if self.display {
                let _ = PowerClearRequest(self.handle, PowerRequestDisplayRequired);
            }
            let _ = PowerClearRequest(self.handle, PowerRequestAwayModeRequired);
            let _ = PowerClearRequest(self.handle, PowerRequestExecutionRequired);
            let _ = PowerClearRequest(self.handle, PowerRequestSystemRequired);
            let _ = CloseHandle(self.handle);
        }
    }
}

impl ServicePlatform {
    pub fn new(os_lock: OsLock) -> Self {
        Self {
            os_lock,
            guard: GuardHealth {
                hook_alive: false,
                last_physical_input_ms: None,
            },
            overlay: OverlayHealth {
                covered_monitors: 0,
                capture_excluded: false,
                topmost: false,
            },
            arm: None,
            #[cfg(windows)]
            settings: None,
            #[cfg(windows)]
            settings_required: false,
            #[cfg(windows)]
            power_request: None,
        }
    }

    #[cfg(windows)]
    pub fn install_engine(&mut self, engine: crate::settings::SettingsEngine) {
        self.settings = Some(engine);
    }

    #[cfg(windows)]
    pub fn require_settings(&mut self) {
        self.settings_required = true;
    }

    #[cfg(all(windows, test))]
    pub(crate) fn settings_are_required(&self) -> bool {
        self.settings_required && self.settings.is_none()
    }

    #[cfg(windows)]
    pub fn settings_mut(&mut self) -> Option<&mut crate::settings::SettingsEngine> {
        self.settings.as_mut()
    }

    #[cfg(windows)]
    pub fn poll_settings(&mut self) -> Result<(), &'static str> {
        let Some(engine) = self.settings.as_mut() else {
            return Ok(());
        };
        engine.reassert_if_due()
    }

    /// Whether the journal still records a confirmed OS lock.
    #[cfg(windows)]
    pub fn os_confirmed_marker(&mut self) -> Option<bool> {
        self.settings
            .as_mut()
            .and_then(crate::settings::SettingsEngine::os_confirmed_marker)
    }

    /// The repair `--repair-settings` runs. Refuses unless this logon is the
    /// console again.
    #[cfg(windows)]
    pub fn repair_leftover(&mut self) -> Result<(), &'static str> {
        self.settings.as_mut().ok_or("settings")?.repair_leftover()
    }

    /// This logon is the active console again. Does not write the journal.
    #[cfg(windows)]
    pub fn owner_back(&mut self) -> bool {
        self.settings
            .as_mut()
            .is_some_and(crate::settings::SettingsEngine::owner_back)
    }

    /// Re-evaluate the startup recovery decision after a dying startup host
    /// exits, using the persisted journal and current session identity.
    #[cfg(windows)]
    pub fn decide_recovery(&mut self) -> Result<softlock_core::StartAction, &'static str> {
        self.settings.as_mut().ok_or("settings")?.decide_recovery()
    }

    pub fn set_arm_wait(&mut self, arm: ArmWait) {
        self.arm = Some(arm);
    }

    pub fn arm_wait(&self) -> Option<ArmWait> {
        self.arm.clone()
    }

    /// True when locking has to wait for a Lock Host. The Windows service
    /// installs the slot. Unit tests leave it unset and report `Locked`
    /// with no desktop guard.
    pub fn awaits_host(&self) -> bool {
        self.arm.is_some()
    }

    pub fn set_report(&mut self, guard: GuardHealth, overlay: OverlayHealth) {
        self.guard = guard;
        self.overlay = overlay;
    }
}

/// How long a desktop lock may wait for `HostReady`.
///
/// Fail-closed detection is one second: three missed 250 ms heartbeats, and
/// once that decision is made the OS lock has to confirm inside the same
/// second. A healthy Lock Host reports ready inside that second. Hosted
/// runs arm in tens of milliseconds, and the slow samples stayed under
/// 600 ms, so a shorter cutoff would fail a lock that did arm. One second
/// is that budget. It replaces the old 8 s wait, which left the desktop
/// unguarded for the whole timeout.
pub const ARM_READY_LIMIT: Duration = Duration::from_secs(1);

/// The request thread waits here while another thread watches the Lock Host.
#[derive(Clone)]
pub struct ArmWait {
    inner: Arc<ArmInner>,
}

struct ArmInner {
    slot: Mutex<ArmSlot>,
    cv: Condvar,
}

enum ArmSlot {
    Idle,
    Waiting { dispatched: bool },
    Ready,
    Failed,
}

impl ArmWait {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(ArmInner {
                slot: Mutex::new(ArmSlot::Idle),
                cv: Condvar::new(),
            }),
        }
    }

    /// Marks the slot waiting. Does not block: the caller has to drop the
    /// authority mutex before [`Self::wait_ready`], or the reader cannot
    /// accept `HostReady` and the wait never ends.
    pub fn mark(&self) {
        let mut slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        *slot = ArmSlot::Waiting { dispatched: false };
        self.inner.cv.notify_all();
    }

    /// Atomically claims the one-time dispatch of `ServiceToHost::Arm` for the
    /// current wait so either the request thread or the supervisor sends it
    /// immediately without sending a duplicate.
    pub fn claim_dispatch(&self) -> bool {
        let mut slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let ArmSlot::Waiting { dispatched } = &mut *slot
            && !*dispatched
        {
            *dispatched = true;
            return true;
        }
        false
    }

    /// Releases a claimed dispatch when no host channel was ready yet, letting
    /// the supervisor dispatch once a replacement Lock Host starts.
    pub fn unclaim_dispatch(&self) {
        let mut slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let ArmSlot::Waiting { dispatched } = &mut *slot {
            *dispatched = false;
        }
    }

    /// Blocks until [`Self::ready`] or the arm deadline. Call this only after
    /// releasing the authority mutex.
    pub fn wait_ready(&self) -> bool {
        let mut slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let deadline = Instant::now() + ARM_READY_LIMIT;
        while matches!(*slot, ArmSlot::Waiting { .. }) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            let (next, timeout) = self
                .inner
                .cv
                .wait_timeout(slot, left)
                .unwrap_or_else(|poison| poison.into_inner());
            slot = next;
            if timeout.timed_out() && matches!(*slot, ArmSlot::Waiting { .. }) {
                return false;
            }
        }
        matches!(*slot, ArmSlot::Ready)
    }

    /// The host supervisor calls this when it should send Arm.
    pub fn take_request(&self) -> bool {
        let mut slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if matches!(*slot, ArmSlot::Waiting { .. }) {
            true
        } else {
            let (next, _) = self
                .inner
                .cv
                .wait_timeout(slot, Duration::from_millis(20))
                .unwrap_or_else(|poison| poison.into_inner());
            slot = next;
            matches!(*slot, ArmSlot::Waiting { .. })
        }
    }

    pub fn is_waiting(&self) -> bool {
        let slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        matches!(*slot, ArmSlot::Waiting { .. })
    }

    pub fn is_ready(&self) -> bool {
        let slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        matches!(*slot, ArmSlot::Ready)
    }

    pub fn ready(&self) {
        let mut slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        *slot = ArmSlot::Ready;
        self.inner.cv.notify_all();
    }

    pub fn failed(&self) {
        let mut slot = self
            .inner
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        *slot = ArmSlot::Failed;
        self.inner.cv.notify_all();
    }
}

impl Default for ArmWait {
    fn default() -> Self {
        Self::new()
    }
}

impl InputGuard for ServicePlatform {
    fn arm(&mut self, _sink: PhysicalInputSink) -> Result<(), GuardError> {
        if let Some(wait) = &self.arm {
            // The request thread still holds the authority mutex. Waiting
            // here deadlocks the reader, which has to accept HostReady
            // before it may wake this slot.
            wait.mark();
        }
        self.guard.hook_alive = true;
        Ok(())
    }

    fn disarm(&mut self) {
        self.guard.hook_alive = false;
        #[cfg(windows)]
        {
            self.power_request = None;
        }
    }

    fn set_passthrough(&mut self, _target: Option<PassthroughTarget>) {}

    fn health(&self) -> GuardHealth {
        self.guard
    }
}

impl Overlay for ServicePlatform {
    fn show(&mut self, _look: &LockScreenLook) -> Result<(), OverlayError> {
        if self.overlay.covered_monitors == 0 {
            self.overlay.covered_monitors = 1;
        }
        self.overlay.capture_excluded = true;
        self.overlay.topmost = true;
        Ok(())
    }

    fn update(&mut self, _view: &PromptView) {}

    fn hide(&mut self) {
        self.overlay.covered_monitors = 0;
        self.overlay.capture_excluded = false;
        self.overlay.topmost = false;
    }

    fn health(&self) -> OverlayHealth {
        self.overlay
    }
}

impl SessionControl for ServicePlatform {
    fn console_session(&self) -> SessionId {
        #[cfg(windows)]
        {
            SessionId::from_raw(crate::windows::console_session())
        }
        #[cfg(not(windows))]
        {
            SessionId::from_raw(1)
        }
    }

    fn os_lock(&mut self, session: SessionId) -> Result<(), OsLockError> {
        match self.os_lock {
            OsLock::Fails => Err(OsLockError::Failed),
            OsLock::Succeeds => {
                let _ = session;
                Ok(())
            }
            OsLock::System => {
                #[cfg(windows)]
                {
                    if crate::stub_os_lock() {
                        return crate::windows::lock_session(session.0);
                    }
                    // The chain runs after this mutex is released. Returning
                    // an error keeps the state fail-closed until `drain_os_lock`
                    // confirms it.
                    crate::windows::schedule_os_lock(session.0);
                    Err(OsLockError::Failed)
                }
                #[cfg(not(windows))]
                {
                    let _ = session;
                    Ok(())
                }
            }
        }
    }

    fn session_events(&self) -> std::sync::mpsc::Receiver<SessionEvent> {
        let (_sender, receiver) = std::sync::mpsc::channel();
        receiver
    }
}

impl Hardening for ServicePlatform {
    fn apply(&mut self, plan: &HardeningPlan, journal: &mut Journal) -> Result<(), HardenError> {
        #[cfg(windows)]
        if self.settings_required && self.settings.is_none() {
            crate::audit("settings", &[("result", "failed"), ("reason", "journal")]);
            return Err(HardenError::Failed);
        }
        #[cfg(windows)]
        if let Some(engine) = self.settings.as_mut() {
            engine.stage(journal)?;
        }
        for change in &plan.changes {
            #[cfg(windows)]
            if self.settings.is_some() && softlock_core::lockdown_target(&change.target) {
                continue;
            }
            journal.record(JournalEntry {
                target: change.target.clone(),
                previous: None,
                new_value: change.new_value.clone(),
            });
        }
        journal.flush();
        #[cfg(windows)]
        if let Some(engine) = self.settings.as_mut() {
            engine.persist_and_apply()?;
        }
        Ok(())
    }

    fn keep_os_lock_after_revert(&mut self, keep: bool) {
        #[cfg(windows)]
        if let Some(engine) = self.settings.as_mut() {
            engine.keep_os_lock_after_revert(keep);
        }
        #[cfg(not(windows))]
        {
            let _ = keep;
        }
    }

    fn revert(&mut self, journal: &Journal) -> Result<(), HardenError> {
        #[cfg(windows)]
        if let Some(engine) = self.settings.as_mut() {
            return engine.revert_memory(journal).map_err(|reason| {
                crate::audit("settings", &[("result", "failed"), ("reason", reason)]);
                HardenError::Failed
            });
        }
        #[cfg(not(windows))]
        {
            let _ = journal;
        }
        Ok(())
    }

    fn reassert(&mut self, _journal: &Journal) -> Result<(), HardenError> {
        #[cfg(windows)]
        if let Some(engine) = self.settings.as_mut() {
            engine.reassert_now().map_err(|reason| {
                crate::audit("settings", &[("result", "failed"), ("reason", reason)]);
                HardenError::Failed
            })?;
        }
        Ok(())
    }
}

impl Power for ServicePlatform {
    fn hold(&mut self, request: AwakeRequest) -> Result<AwakeGuard, PowerError> {
        #[cfg(windows)]
        if self.arm.is_some() && request.system_required {
            self.power_request = WindowsPowerRequest::acquire(request.display_required);
        }
        #[cfg(not(windows))]
        let _ = request;
        Ok(AwakeGuard::inactive())
    }

    fn capabilities(&self) -> PowerCaps {
        PowerCaps {
            supported: true,
            modern_standby: cfg!(windows),
        }
    }
}

impl Credentials for ServicePlatform {
    fn verify_password(&self, _user: &UserId, _password: &Secret) -> Verdict {
        Verdict::Rejected
    }

    fn verify_secret(&self, _method: &softlock_core::MethodId, _secret: &Secret) -> Verdict {
        // A credential verdict carries no nonce. The Service unlocks only
        // through `AdoptLaunchNonce` and `Verified`.
        Verdict::Rejected
    }
}

impl PolicySettings for ServicePlatform {
    fn policy(&self, _setting: PolicySetting) -> Option<String> {
        None
    }

    fn set_policy(&mut self, _setting: PolicySetting, _value: &str) {}

    fn clear_policy(&mut self, _setting: PolicySetting) {}
}

impl EncryptionStatus for ServicePlatform {
    fn system_volume(&self) -> DiskEncryption {
        crate::encryption::cached_system_volume_encryption()
    }
}

#[cfg(test)]
mod tests {
    use super::ArmWait;

    #[test]
    fn arm_wait_claims_dispatch_once_until_unclaimed_or_remarked() {
        let arm = ArmWait::new();
        assert!(!arm.claim_dispatch(), "idle slot must not claim dispatch");
        arm.mark();
        assert!(arm.claim_dispatch(), "first claim after mark must succeed");
        assert!(
            !arm.claim_dispatch(),
            "second claim must not send a duplicate Arm"
        );
        arm.unclaim_dispatch();
        assert!(
            arm.claim_dispatch(),
            "unclaiming allows the supervisor to dispatch once a host spawns"
        );
        arm.ready();
        assert!(!arm.claim_dispatch(), "ready slot must not claim dispatch");
        arm.mark();
        assert!(
            arm.claim_dispatch(),
            "a new mark resets dispatch claim state"
        );
    }
}
