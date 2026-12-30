//! The service is the lock authority.
//!
//! A public request cannot unlock. The only unlock is `Verified` carrying the
//! nonce this service drew for the Lock Host, compared with `eq_ct` and then
//! dropped. Host exit, missed heartbeats, and a guard-down report retry the
//! OS lock. When that lock is held the session is `OsLocked` and a replacement
//! host is not armed. When it is not, the guard stays up. Neither path enters
//! Unlocked.

use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use zeroize::Zeroize;

use crate::password_shape::PasswordLogon;
use softlock_core::{
    CONFIG_ERRORS_NAME, Event, GuardHealth, HeartbeatReport, HostToService, LaunchNonce,
    LockController, LockSource, LockState, MethodId, OverlayHealth, RequestKind, ResponseKind,
    Role, Secret, ServiceToHost, StateName, Verdict, decode_request_frame, hash_softlock_pin,
    verify_softlock_pin,
};

use crate::log::{audit, source_name};
use crate::platform::{ARM_READY_LIMIT, ArmWait, ServicePlatform};
use crate::updater::ServiceUpdater;

#[cfg(test)]
pub(crate) static PASSWORD_LOGON_CALLS: AtomicUsize = AtomicUsize::new(0);
#[cfg(test)]
pub(crate) static LOCKOUT_POLICY_READS: AtomicUsize = AtomicUsize::new(0);

fn password_path_off(code: u32) -> bool {
    // 1909 locked out, 1330 password expired, 1907 must change, 1385 logon
    // type not granted, 1327 account restriction, 1311 no logon servers.
    matches!(code, 1909 | 1330 | 1907 | 1385 | 1327 | 1311)
}

const SILENCE: Duration = Duration::from_millis(750);
const OS_LOCK_RETRY: Duration = Duration::from_secs(1);

/// True when `current` is a fall-back the subscriber has not been shown.
/// Starting `previous` at `None` replays a fall-back that already happened.
pub fn fallback_is_new(
    previous: Option<softlock_core::Fallback>,
    current: Option<softlock_core::Fallback>,
) -> bool {
    current.is_some() && current != previous
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostLoss {
    Exited,
    Silent,
    GuardDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostAction {
    Hold,
    /// `arm` is set only while the session is still locked. After a normal
    /// unlock the replacement host stays idle.
    Respawn {
        arm: bool,
    },
    RetryLock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostFault {
    ForgedNonce,
}

pub struct Authority {
    controller: LockController<ServicePlatform>,
    launch: Option<LaunchNonce>,
    pin_hash: Option<String>,
    dev_pin: bool,
    note_len: Option<usize>,
    host_ready: bool,
    last_beat: Option<Instant>,
    next_os_retry: Option<Instant>,
    /// `Lock` to `HostReady`. Cleared once the host is ready or lost.
    arm_deadline: Option<Instant>,
    /// The hung host is still alive and has to be replaced.
    arm_replace: bool,
    config_dir: Option<PathBuf>,
    /// Set when durable configuration state records are missing or corrupted
    /// after migration so writes are refused until authority is restored.
    durable_authority_lost: bool,
    /// Monotonic deadline for the PIN backoff. Wall-clock changes do not
    /// move `Instant`, so they cannot expire this early. Password waits are
    /// not this deadline.
    backoff_deadline: Option<Instant>,
    /// Password failures that still count inside the Windows observation
    /// window. PIN failures are not stored here.
    password_attempts: Vec<softlock_core::PasswordStamp>,
    /// Set when the journal cannot be read. Holds until the live observation
    /// window has passed on both clocks since this stamp.
    password_journal_block: Option<softlock_core::PasswordStamp>,
    /// A logon result that means further password checks cannot be safe for
    /// this lock. Cleared when the next lock starts.
    password_off: Option<u32>,
    updater: ServiceUpdater,
    last_self_check_utc_ms: u64,
    hello_availability: softlock_core::HelloAvailability,
    hello_requested: bool,
    pending_confirm_nonce: Option<LaunchNonce>,
    confirmed_sensitive: bool,
    last_pause_summary: Option<softlock_core::PauseSummary>,
}

impl Authority {
    pub fn new(platform: ServicePlatform, dev_pin: bool) -> Self {
        Self {
            controller: LockController::new(platform),
            launch: None,
            pin_hash: None,
            dev_pin,
            note_len: None,
            host_ready: false,
            last_beat: None,
            next_os_retry: None,
            arm_deadline: None,
            arm_replace: false,
            config_dir: None,
            durable_authority_lost: false,
            backoff_deadline: None,
            password_attempts: Vec::new(),
            password_journal_block: None,
            password_off: None,
            updater: ServiceUpdater::production(),
            last_self_check_utc_ms: current_utc_ms(),
            hello_availability: softlock_core::HelloAvailability::Available,
            hello_requested: false,
            pending_confirm_nonce: None,
            confirmed_sensitive: false,
            last_pause_summary: None,
        }
    }

    pub fn with_updater(mut self, updater: ServiceUpdater) -> Self {
        self.updater = updater;
        self
    }

    /// Copy password attempts the settings journal still has. Called after the
    /// engine boots, including when the lock itself has already been reverted.
    pub fn adopt_password_window(&mut self) {
        #[cfg(windows)]
        if let Some(engine) = self.controller.platform_mut().settings_mut() {
            self.password_attempts = engine.password_attempts();
        }
    }

    /// The journal cannot be read. Fill the live policy's attempt cap and
    /// hold the path for one observation window, instead of a single stamp
    /// against the fail-closed limit of one.
    pub fn block_password_path(&mut self) {
        let policy = self.lockout_policy();
        let now = crate::clock::password_clock();
        let stamp = softlock_core::PasswordStamp {
            tick: now.tick.max(1),
            wall_ms: now.wall_ms.max(1),
        };
        if let Some(limit) = softlock_core::password_attempt_limit(policy.threshold)
            && limit > 0
        {
            self.password_attempts = vec![stamp; limit as usize];
        }
        self.password_journal_block = Some(stamp);
    }

    /// Loads a file that already exists when the service starts. If a valid
    /// service-controlled atomic state record (or its backup mirror) exists in
    /// `config_dir`, both the authoritative document and its revision are restored
    /// and reconciled with `config.toml`. Distinguishes a virgin store from
    /// complete authority-record loss and refuses writes when authority is lost.
    pub fn load_existing_config(&mut self, text: &str) {
        self.durable_authority_lost = false;
        if let Some(dir) = self.config_dir.clone() {
            let Ok(_lock) = acquire_config_dir_lock(&dir) else {
                self.durable_authority_lost = true;
                return;
            };
            match read_durable_config_status(&dir) {
                DurableConfigStatus::Authoritative(record) => {
                    if self
                        .controller
                        .install_startup_config_with_revision(&record.toml, record.revision)
                        .is_ok()
                    {
                        return;
                    }
                    self.durable_authority_lost = true;
                }
                DurableConfigStatus::AuthorityLost => {
                    self.durable_authority_lost = true;
                }
                DurableConfigStatus::Virgin => {}
            }
        }
        match self.controller.install_startup_config(text) {
            Ok(()) => {}
            Err(errors) => {
                self.record_config_result(&ResponseKind::Invalid { errors });
            }
        }
    }

    pub fn set_config_dir(&mut self, dir: PathBuf) {
        self.config_dir = Some(dir);
    }

    pub fn lock_screen_message(&self) -> Option<String> {
        let message = self.controller.config_message();
        if message.is_empty() {
            None
        } else {
            Some(message.to_string())
        }
    }

    pub fn lock_screen_look(&self) -> softlock_core::LockScreenLook {
        self.controller.config_lock_screen_look()
    }

    pub fn unlock_offers(&self) -> (bool, bool) {
        (self.pin_hash.is_some(), true)
    }

    pub fn arm_backoff_from_controller(&mut self, now: Instant) {
        let delay = self.controller.backoff_delay();
        self.backoff_deadline = if delay.is_zero() {
            None
        } else {
            Some(now + delay)
        };
    }

    pub fn platform_mut(&mut self) -> &mut ServicePlatform {
        self.controller.platform_mut()
    }

    pub fn arm_wait(&self) -> Option<ArmWait> {
        self.controller.platform().arm_wait()
    }

    pub fn notify(&mut self, event: Event) {
        self.controller.handle(event);
    }

    pub fn recheck_startup_recovery(&mut self, action: softlock_core::StartAction) -> bool {
        self.controller.recheck_startup_recovery(action)
    }

    pub fn release_after_repair(&mut self) {
        self.controller.release_after_repair();
    }

    pub fn session_os_locked(&self) -> bool {
        self.controller.session_os_locked()
    }

    pub fn state(&self) -> &LockState {
        self.controller.state()
    }

    pub fn state_name(&self) -> StateName {
        self.public_state(self.controller.state().name())
    }

    /// The controller enters `Locked` as soon as the arm slot is marked, so a
    /// lost host still fails closed. The hooks are not in until `HostReady`.
    /// Until then the public name stays `Arming`. A platform with no arm slot
    /// has no desktop guard to wait for and reports `Locked` immediately.
    fn public_state(&self, name: StateName) -> StateName {
        if name == StateName::Locked && self.controller.platform().awaits_host() && !self.host_ready
        {
            StateName::Arming
        } else {
            name
        }
    }

    pub fn last_fallback(&self) -> Option<softlock_core::Fallback> {
        self.controller.notifications().back().copied()
    }

    pub fn recovery_due(&self) -> bool {
        self.controller.recovery_due()
    }

    pub fn os_lock_attempts(&self) -> u32 {
        self.controller.os_lock_attempts()
    }

    pub fn os_lock_unavailable(&self) -> bool {
        self.controller.os_lock_unavailable()
    }

    pub fn returned_to_unlocked(&self) -> bool {
        self.controller.returned_to_unlocked()
    }

    pub fn fail_closed_acknowledged(&self) -> bool {
        self.controller.fail_closed_acknowledged()
    }

    pub fn set_fail_closed_acknowledged(&mut self, accepted: bool) {
        self.controller.set_fail_closed_acknowledged(accepted);
    }

    pub fn pin_hash(&self) -> Option<&str> {
        self.pin_hash.as_deref()
    }

    pub fn install_pin_hash(&mut self, hash: String) {
        self.pin_hash = Some(hash);
    }

    pub fn note_len(&self) -> Option<usize> {
        self.note_len
    }

    /// Test observation. Production code reads the field directly.
    #[cfg(any(test, feature = "simulated-physical"))]
    pub fn host_ready(&self) -> bool {
        self.host_ready
    }

    /// The replacement Lock Host arms only while this service is still the
    /// thing holding the session. `OsLocked`, and `FailingClosed` after the
    /// OS lock has succeeded, do not get another armed host. After unlock the
    /// replacement waits for the next Lock.
    pub fn session_needs_a_host(&self) -> bool {
        match self.controller.state() {
            LockState::Locked { .. } | LockState::Arming { .. } => true,
            LockState::FailingClosed { .. } => self.os_lock_unavailable(),
            _ => false,
        }
    }

    /// Records a heartbeat time. The desktop service does this when a frame arrives.
    pub fn record_beat(&mut self, at: Instant) {
        self.last_beat = Some(at);
        self.host_ready = true;
    }

    /// Draws the nonce the Lock Host must present. The previous one is dropped.
    pub fn issue_launch_nonce(&mut self) -> Option<LaunchNonce> {
        let nonce = LaunchNonce::generate().ok()?;
        self.launch = Some(LaunchNonce::from_bytes(*nonce.as_bytes()));
        self.host_ready = false;
        self.last_beat = None;
        Some(nonce)
    }

    pub fn handle_public(&mut self, role: Role, kind: RequestKind) -> ResponseKind {
        match kind {
            RequestKind::ConfirmSensitiveChange { token } => {
                self.confirm_sensitive_change(role, &token)
            }
            RequestKind::PutConfig {
                toml,
                base_revision,
            } => {
                // Consume an app confirmation even when a durable precondition fails.
                let confirmed = role == Role::App && std::mem::take(&mut self.confirmed_sensitive);
                // D-14: Serialize writers across threads and OS processes via an
                // exclusive lock file in config_dir, check durable authority status,
                // and re-verify base_revision against committed on-disk state.
                let _durable_guard = if let Some(dir) = &self.config_dir {
                    match acquire_config_dir_lock(dir) {
                        Ok(guard) => Some(guard),
                        Err(err) => {
                            let response = ResponseKind::Invalid {
                                errors: vec![format!("Could not persist settings: {err}")],
                            };
                            self.record_config_result(&response);
                            return response;
                        }
                    }
                } else {
                    None
                };
                if self.durable_authority_lost {
                    let response = ResponseKind::Invalid {
                        errors: vec![
                            "Could not establish durable configuration authority: state records are missing or corrupted"
                                .to_string(),
                        ],
                    };
                    self.record_config_result(&response);
                    return response;
                }
                if let Some(dir) = &self.config_dir {
                    match read_durable_config_status(dir) {
                        DurableConfigStatus::Authoritative(durable) => {
                            if durable.revision != base_revision {
                                let response = ResponseKind::Conflict;
                                self.record_config_result(&response);
                                return response;
                            }
                        }
                        DurableConfigStatus::AuthorityLost => {
                            self.durable_authority_lost = true;
                            let response = ResponseKind::Invalid {
                                errors: vec![
                                    "Could not establish durable configuration authority: state records are missing or corrupted"
                                        .to_string(),
                                ],
                            };
                            self.record_config_result(&response);
                            return response;
                        }
                        DurableConfigStatus::Virgin => {}
                    }
                }
                let prev_toml = self.controller.config_toml().to_owned();
                let prev_revision = self.controller.config_revision();
                let mut response = if confirmed {
                    self.controller.apply_confirmed_config(toml, base_revision)
                } else {
                    self.controller.handle(Event::Public {
                        role,
                        kind: RequestKind::PutConfig {
                            toml,
                            base_revision,
                        },
                    });
                    self.response()
                };
                if matches!(response, ResponseKind::Applied)
                    && let Some(dir) = &self.config_dir
                {
                    let new_toml = self.controller.config_toml().to_owned();
                    let new_revision = self.controller.config_revision();
                    if let Err(err) = persist_config_record(
                        dir,
                        new_revision,
                        &new_toml,
                        &prev_toml,
                        prev_revision,
                    ) {
                        self.controller
                            .restore_config_state(&prev_toml, prev_revision);
                        response = ResponseKind::Invalid {
                            errors: vec![format!("Could not persist settings: {err}")],
                        };
                    }
                }
                self.record_config_result(&response);
                response
            }
            RequestKind::SetPin { pin } => self.set_pin(role, &pin),
            RequestKind::ClearPin => self.clear_pin(role),
            RequestKind::RevealPin => self.reveal_pin(role),
            RequestKind::CheckUpdate => self.check_update(role),
            RequestKind::InstallUpdate {
                version,
                confirm_downgrade,
                manifest_json,
                manifest_sig,
                artifact_path,
                artifact_sig,
            } => self.install_update(
                role,
                &version,
                confirm_downgrade,
                manifest_json.as_deref(),
                manifest_sig.as_deref(),
                artifact_path.as_deref(),
                artifact_sig.as_deref(),
            ),
            RequestKind::Lock { source, note } => {
                self.remember_lock(source, note.as_deref());
                drop(note);
                self.controller.handle(Event::Public {
                    role,
                    kind: RequestKind::Lock { source, note: None },
                });
                let response = self.response();
                if matches!(response, ResponseKind::Accepted) {
                    self.note_lock_armed();
                }
                response
            }
            RequestKind::GetStatus => {
                self.last_self_check_utc_ms = current_utc_ms();
                self.controller.handle(Event::Public {
                    role,
                    kind: RequestKind::GetStatus,
                });
                self.response()
            }
            other => {
                self.controller.handle(Event::Public { role, kind: other });
                let response = self.response();
                self.record_config_result(&response);
                response
            }
        }
    }
}

fn current_utc_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

const CONFIG_STATE_NAME: &str = "config.state.json";
const CONFIG_STATE_BACKUP_NAME: &str = "config.state.bak.json";
const CONFIG_ORIG_BACKUP_NAME: &str = "config.toml.orig";
const CONFIG_FILE_NAME: &str = "config.toml";
const CONFIG_LOCK_NAME: &str = ".config.lock";

struct PersistedConfigRecord {
    revision: u64,
    toml: String,
}

enum DurableConfigStatus {
    Authoritative(PersistedConfigRecord),
    Virgin,
    AuthorityLost,
}

struct ConfigDirLockGuard {
    _file: std::fs::File,
    _mem: std::sync::MutexGuard<'static, ()>,
}

fn acquire_config_dir_lock(dir: &Path) -> Result<ConfigDirLockGuard, String> {
    static DURABLE_CONFIG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let mem = DURABLE_CONFIG_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if !dir.is_dir() || is_reparse_or_symlink(dir) {
        return Err("config directory unavailable".to_string());
    }
    let lock_path = dir.join(CONFIG_LOCK_NAME);
    if is_reparse_or_symlink(&lock_path) {
        return Err("refusing symlink or reparse lock file".to_string());
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| format!("open config lock failed: {e}"))?;
    file.lock()
        .map_err(|e| format!("acquire config lock failed: {e}"))?;
    Ok(ConfigDirLockGuard {
        _file: file,
        _mem: mem,
    })
}

fn is_reparse_or_symlink(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        meta.file_type().is_symlink()
            || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

fn atomic_write_file(target: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    let parent = target
        .parent()
        .ok_or_else(|| "missing config directory".to_string())?;
    if is_reparse_or_symlink(parent) || is_reparse_or_symlink(target) {
        return Err("refusing symlink or reparse point".to_string());
    }
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "invalid target filename".to_string())?;
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(".{name}.tmp.{}.{seq}", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("create temp failed: {e}"))?;
    if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("write temp failed: {e}"));
    }
    drop(file);
    if let Err(e) = std::fs::rename(&tmp, target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("atomic replace failed: {e}"));
    }
    Ok(())
}

fn parse_record_file(path: &Path) -> Option<PersistedConfigRecord> {
    if is_reparse_or_symlink(path) {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let revision = value.get("revision")?.as_u64()?;
    let toml = value.get("toml")?.as_str()?.to_owned();
    if revision == 0 || softlock_core::Config::parse(&toml).is_err() {
        return None;
    }
    Some(PersistedConfigRecord { revision, toml })
}

fn persist_config_record(
    dir: &Path,
    revision: u64,
    toml: &str,
    prev_toml: &str,
    prev_revision: u64,
) -> Result<(), String> {
    if !dir.is_dir() || is_reparse_or_symlink(dir) {
        return Err("config directory unavailable".to_string());
    }
    let state_bytes = serde_json::to_vec(&serde_json::json!({
        "revision": revision,
        "toml": toml,
    }))
    .map_err(|e| format!("serialize config record: {e}"))?;
    let state_path = dir.join(CONFIG_STATE_NAME);
    let backup_path = dir.join(CONFIG_STATE_BACKUP_NAME);
    let orig_path = dir.join(CONFIG_ORIG_BACKUP_NAME);
    let config_path = dir.join(CONFIG_FILE_NAME);

    // Before exposing the first compatibility projection, anchor the prior
    // acknowledged pair. A crash before the first primary commit can now
    // recover from the baseline mirror, even if no TOML file existed.
    if !state_path.exists() && !backup_path.exists() && !orig_path.exists() {
        let baseline = serde_json::to_vec(&serde_json::json!({
            "revision": prev_revision,
            "toml": prev_toml,
        }))
        .map_err(|e| format!("serialize baseline: {e}"))?;
        atomic_write_file(&backup_path, &baseline)?;
    }

    // Preserve the original pre-migration config.toml once for rollback compatibility.
    // Failure to preserve the original backup aborts first migration cleanly.
    if !orig_path.exists() && config_path.is_file() {
        if is_reparse_or_symlink(&config_path) || is_reparse_or_symlink(&orig_path) {
            return Err("refusing symlink or reparse backup".to_string());
        }
        let orig_bytes =
            std::fs::read(&config_path).map_err(|e| format!("read original config failed: {e}"))?;
        atomic_write_file(&orig_path, &orig_bytes)?;
    }

    let prev_state_bytes = if state_path.exists() && !is_reparse_or_symlink(&state_path) {
        std::fs::read(&state_path).ok()
    } else {
        None
    };

    // Write config.toml FIRST before advancing the authoritative commit point (config.state.json).
    // If config.toml is locked/unwritable, config.state.json remains untouched at the prior revision.
    atomic_write_file(&config_path, toml.as_bytes())?;

    // Commit the single authoritative (revision, toml) record atomically; if this fails,
    // roll back config.toml to prev_toml so disk stays consistent with in-memory rollback.
    if let Err(err) = atomic_write_file(&state_path, &state_bytes) {
        let _ = atomic_write_file(&config_path, prev_toml.as_bytes());
        return Err(err);
    }

    // Update recoverable backup mirror atomically; if the mirror cannot be updated
    // (e.g. denied/locked), roll back both config.state.json and config.toml so we
    // never acknowledge a write whose backup mirror could later restore an older revision.
    if let Err(err) = atomic_write_file(&backup_path, &state_bytes) {
        match prev_state_bytes {
            Some(prev_bytes) => {
                let _ = atomic_write_file(&state_path, &prev_bytes);
            }
            None => {
                let _ = std::fs::remove_file(&state_path);
            }
        }
        let _ = atomic_write_file(&config_path, prev_toml.as_bytes());
        return Err(err);
    }
    Ok(())
}

fn reconcile_compatibility_toml(dir: &Path, toml: &str) {
    let config_path = dir.join(CONFIG_FILE_NAME);
    if is_reparse_or_symlink(&config_path) {
        return;
    }
    let current = std::fs::read_to_string(&config_path).ok();
    if current.as_deref() != Some(toml) {
        let _ = atomic_write_file(&config_path, toml.as_bytes());
    }
}

fn read_durable_config_status(dir: &Path) -> DurableConfigStatus {
    if !dir.is_dir() || is_reparse_or_symlink(dir) {
        return DurableConfigStatus::AuthorityLost;
    }
    let state_path = dir.join(CONFIG_STATE_NAME);
    let backup_path = dir.join(CONFIG_STATE_BACKUP_NAME);
    let orig_path = dir.join(CONFIG_ORIG_BACKUP_NAME);

    if let Some(primary) = parse_record_file(&state_path) {
        reconcile_compatibility_toml(dir, &primary.toml);
        let mirror_current = parse_record_file(&backup_path)
            .is_some_and(|b| b.revision == primary.revision && b.toml == primary.toml);
        if !mirror_current
            && let Ok(bytes) = serde_json::to_vec(&serde_json::json!({
                "revision": primary.revision,
                "toml": &primary.toml,
            }))
        {
            let _ = atomic_write_file(&backup_path, &bytes);
        }
        return DurableConfigStatus::Authoritative(primary);
    }

    if let Some(backup) = parse_record_file(&backup_path) {
        // Self-repair missing or truncated primary state record from the committed mirror
        // and reconcile compatibility config.toml deterministically.
        if let Ok(bytes) = serde_json::to_vec(&serde_json::json!({
            "revision": backup.revision,
            "toml": &backup.toml,
        })) {
            let _ = atomic_write_file(&state_path, &bytes);
        }
        reconcile_compatibility_toml(dir, &backup.toml);
        return DurableConfigStatus::Authoritative(backup);
    }

    if state_path.exists()
        || backup_path.exists()
        || orig_path.exists()
        || is_reparse_or_symlink(&state_path)
        || is_reparse_or_symlink(&backup_path)
        || is_reparse_or_symlink(&orig_path)
    {
        return DurableConfigStatus::AuthorityLost;
    }

    DurableConfigStatus::Virgin
}

fn write_errors(path: &Path, errors: &[String]) -> std::io::Result<()> {
    let body = errors.join("\n");
    #[cfg(windows)]
    {
        crate::config_file::write_bytes(path, body.as_bytes())
    }
    #[cfg(not(windows))]
    {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if let Ok(meta) = std::fs::symlink_metadata(path)
            && meta.file_type().is_symlink()
        {
            return Err(std::io::Error::other("reparse"));
        }
        std::fs::write(path, body)
    }
}

impl Authority {
    fn record_config_result(&self, response: &ResponseKind) {
        let Some(dir) = &self.config_dir else {
            return;
        };
        let path = dir.join(CONFIG_ERRORS_NAME);
        match response {
            ResponseKind::Invalid { errors } => {
                let _ = write_errors(&path, errors);
            }
            ResponseKind::Applied => {
                #[cfg(windows)]
                {
                    let _ = crate::config_file::remove_file(&path);
                }
                #[cfg(not(windows))]
                {
                    if let Ok(meta) = std::fs::symlink_metadata(&path)
                        && meta.file_type().is_symlink()
                    {
                        return;
                    }
                    let _ = std::fs::remove_file(&path);
                }
            }
            _ => {}
        }
    }

    pub fn handle_public_frame(&mut self, role: Role, bytes: &[u8]) -> ResponseKind {
        match decode_request_frame(bytes) {
            Ok(decoded) => self.handle_public(role, decoded.kind),
            Err(_) => {
                audit("rejected", &[("reason", "malformed")]);
                ResponseKind::Unauthorized
            }
        }
    }

    pub fn accept_host(
        &mut self,
        message: HostToService,
    ) -> Result<Option<ServiceToHost>, HostFault> {
        if !self.matches_launch(message.nonce()) {
            audit("rejected", &[("reason", "nonce")]);
            return Err(HostFault::ForgedNonce);
        }
        match message {
            HostToService::HostHello { .. } => Ok(None),
            HostToService::HostReady { monitors, .. } => {
                self.host_ready = true;
                self.arm_deadline = None;
                self.arm_replace = false;
                self.last_beat = Some(Instant::now());
                self.controller.platform_mut().set_report(
                    GuardHealth {
                        hook_alive: true,
                        last_physical_input_ms: None,
                    },
                    OverlayHealth {
                        covered_monitors: monitors.max(1),
                        capture_excluded: true,
                        topmost: true,
                    },
                );
                Ok(None)
            }
            HostToService::Heartbeat {
                seq,
                guard,
                overlay,
                ..
            } => {
                self.last_beat = Some(Instant::now());
                self.last_self_check_utc_ms = current_utc_ms();
                self.host_ready = guard.hook_alive;
                self.controller.platform_mut().set_report(guard, overlay);
                self.controller.handle(Event::Heartbeat(HeartbeatReport {
                    seq,
                    guard,
                    overlay,
                }));
                Ok(None)
            }
            HostToService::GuardDown { .. } => {
                self.note_host_lost(HostLoss::GuardDown);
                Ok(None)
            }
            HostToService::HardLock { .. } => {
                self.controller.handle(Event::Public {
                    role: Role::LockHost,
                    kind: RequestKind::HardLock,
                });
                Ok(None)
            }
            HostToService::SubmitSecret { method, secret, .. } => {
                Ok(Some(self.decide_secret(&method, secret)))
            }
            HostToService::RequestHello { .. } => {
                if self.hello_availability == softlock_core::HelloAvailability::Available {
                    self.hello_requested = true;
                }
                Ok(None)
            }
        }
    }

    pub fn hello_availability(&self) -> softlock_core::HelloAvailability {
        self.hello_availability
    }

    pub fn set_hello_availability(&mut self, availability: softlock_core::HelloAvailability) {
        self.hello_availability = availability;
    }

    pub fn take_hello_request(&mut self) -> bool {
        std::mem::take(&mut self.hello_requested)
    }

    pub fn offered_methods(&self) -> Vec<softlock_core::MethodId> {
        let configured = softlock_core::Config::parse(self.controller.config_toml())
            .map(|cfg| cfg.parsed().unlock.methods.clone())
            .unwrap_or_else(|_| vec!["windows_hello".to_string()]);
        let (pin, password) = self.unlock_offers();
        softlock_core::offered_unlock_methods(&configured, self.hello_availability, pin, password)
    }

    pub fn hello_offered(&self) -> bool {
        self.offered_methods()
            .contains(&softlock_core::MethodId::windows_hello())
    }

    /// Starts a Windows Hello verification attempt by drawing a single-use
    /// Broker nonce inside the controller. Returns `None` if Windows Hello is
    /// not enrolled or the controller is not in a nonce-unlockable state.
    pub fn begin_hello_unlock(&mut self) -> Option<LaunchNonce> {
        if self.hello_availability != softlock_core::HelloAvailability::Available {
            return None;
        }
        self.controller.handle(Event::RequestHello);
        self.controller.broker_nonce()
    }

    /// Accepts a verdict arriving on the Service's private Broker pipe.
    /// Rejects any forged or replayed nonce with [`HostFault::ForgedNonce`].
    pub fn accept_broker(
        &mut self,
        message: softlock_core::BrokerToService,
    ) -> Result<bool, HostFault> {
        let softlock_core::BrokerToService::BrokerVerdict {
            verdict,
            availability,
            nonce,
        } = message;
        let matches = self
            .controller
            .broker_nonce()
            .is_some_and(|expected| expected.eq_ct(&nonce));
        if !matches {
            audit("rejected", &[("reason", "broker_nonce")]);
            return Err(HostFault::ForgedNonce);
        }
        self.hello_availability = availability;
        match verdict {
            softlock_core::BrokerVerdictKind::Verified => {
                self.controller.handle(Event::Verified { nonce });
                let unlocked = matches!(self.controller.state(), LockState::Unlocked);
                if unlocked {
                    self.note_len = None;
                    self.backoff_deadline = None;
                    self.password_off = None;
                    self.controller.acknowledge_recovery();
                    self.host_ready = false;
                    audit("unlock", &[("method", "windows_hello")]);
                }
                Ok(unlocked)
            }
            _ => {
                // Consume the single-use Broker nonce on any non-verified verdict
                // so it cannot be replayed later.
                self.controller.clear_broker_nonce();
                Ok(false)
            }
        }
    }

    /// Starts a one-time Broker verification for a sensitive setting change
    /// (`PutConfig` on sensitive tables, `SetPin`, or `ClearPin`).
    pub fn begin_sensitive_confirmation(&mut self) -> Option<LaunchNonce> {
        if !matches!(self.controller.state(), LockState::Unlocked) {
            return None;
        }
        let nonce = LaunchNonce::generate().ok()?;
        let copy = LaunchNonce::from_bytes(*nonce.as_bytes());
        self.pending_confirm_nonce = Some(copy);
        self.confirmed_sensitive = false;
        Some(nonce)
    }

    /// Accepts a Broker verdict for a pending sensitive-change confirmation.
    /// A verified verdict with a matching single-use nonce grants one sensitive
    /// write; any failed or cancelled verdict leaves the config unchanged.
    pub fn accept_sensitive_broker_verdict(
        &mut self,
        message: softlock_core::BrokerToService,
    ) -> Result<bool, HostFault> {
        let softlock_core::BrokerToService::BrokerVerdict {
            verdict,
            availability,
            nonce,
        } = message;
        let expected = self.pending_confirm_nonce.take();
        let matches = expected.is_some_and(|exp| exp.eq_ct(&nonce));
        if !matches {
            self.confirmed_sensitive = false;
            audit("rejected", &[("reason", "confirm_nonce")]);
            return Err(HostFault::ForgedNonce);
        }
        self.hello_availability = availability;
        if verdict == softlock_core::BrokerVerdictKind::Verified {
            self.confirmed_sensitive = true;
            audit("sensitive-confirm", &[("result", "verified")]);
            Ok(true)
        } else {
            self.confirmed_sensitive = false;
            audit("sensitive-confirm", &[("result", "denied")]);
            Ok(false)
        }
    }

    /// Routes an external config-file edit through the exact same confirmation
    /// gate as `PutConfig`. Sensitive changes return `NeedsConfirmation` and
    /// leave the active config untouched until confirmed.
    pub fn apply_config_file_change(&mut self, toml: String) -> ResponseKind {
        let revision = self.controller.config_revision();
        self.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml,
                base_revision: revision,
            },
        )
    }

    /// Evaluates `ListRunningApps` against a process snapshot. Enforces App-only
    /// and Unlocked-only access before building suggestions.
    pub fn list_running_apps_from(
        &self,
        role: Role,
        processes: &[softlock_core::ProcessSnapshot],
        ctx: &softlock_core::PauseContext,
    ) -> ResponseKind {
        if role != Role::App {
            return ResponseKind::Unauthorized;
        }
        if !matches!(self.controller.state(), LockState::Unlocked) {
            return ResponseKind::Locked;
        }
        let apps = softlock_core::list_running_app_candidates(processes, ctx);
        ResponseKind::RunningApps { apps }
    }

    /// Returns the currently active `[pause]` configuration.
    pub fn pause_config(&self) -> softlock_core::PauseSection {
        softlock_core::Config::parse(self.controller.config_toml())
            .map(|c| c.parsed().pause.clone())
            .unwrap_or_default()
    }

    /// Records the post-unlock pause summary to deliver to App subscribers.
    pub fn record_pause_summary(&mut self, summary: softlock_core::PauseSummary) {
        self.last_pause_summary = Some(summary);
    }

    /// Pops the most recent post-unlock `PauseSummary` event, if any.
    pub fn take_pause_summary(&mut self) -> Option<softlock_core::PauseSummary> {
        self.last_pause_summary.take()
    }

    fn confirm_sensitive_change(&mut self, role: Role, token: &Secret) -> ResponseKind {
        if role != Role::App {
            return ResponseKind::Unauthorized;
        }
        if !matches!(self.controller.state(), LockState::Unlocked) {
            return ResponseKind::Locked;
        }
        if self.confirmed_sensitive {
            return ResponseKind::Ok;
        }
        let Some(expected) = self.pending_confirm_nonce.take() else {
            self.confirmed_sensitive = false;
            return ResponseKind::Unauthorized;
        };
        let raw_match = token.expose().len() == expected.as_bytes().len()
            && softlock_core::Secret::new(expected.as_bytes()) == *token;
        if raw_match {
            self.confirmed_sensitive = true;
            audit("sensitive-confirm", &[("result", "ok")]);
            ResponseKind::Ok
        } else {
            self.confirmed_sensitive = false;
            audit("sensitive-confirm", &[("result", "rejected")]);
            ResponseKind::Unauthorized
        }
    }

    pub fn note_os_lock_held(&mut self) {
        self.controller.note_os_lock_held();
    }

    /// A new subscriber must start from the fall-back already recorded, or the
    /// stream treats that old value as a new event.
    pub fn fallback_stream_start(&self) -> Option<softlock_core::Fallback> {
        self.last_fallback()
    }

    pub fn note_host_lost(&mut self, loss: HostLoss) {
        self.host_ready = false;
        self.last_beat = None;
        self.arm_deadline = None;
        if let Some(arm) = self.arm_wait() {
            arm.failed();
        }
        #[cfg(windows)]
        if matches!(loss, HostLoss::Exited | HostLoss::Silent) {
            crate::windows::mark_host_unavailable(loss);
        }
        let (event, kind) = match loss {
            HostLoss::Exited => (Event::HostExited, "exited"),
            HostLoss::Silent => (Event::HostSilent, "silent"),
            HostLoss::GuardDown => (Event::GuardDown, "guard-down"),
        };
        audit("host-lost", &[("kind", kind)]);
        if matches!(
            self.controller.state(),
            LockState::Locked { .. } | LockState::Arming { .. } | LockState::FailingClosed { .. }
        ) {
            self.controller.handle(event);
        }
    }

    /// The arm slot is still waiting and `HostReady` did not arrive. Fails
    /// closed, and asks the supervisor to replace a host that is still alive.
    pub fn expire_arm_wait(&mut self) {
        if self.host_ready
            || !matches!(
                self.controller.state(),
                LockState::Locked { .. } | LockState::Arming { .. }
            )
        {
            return;
        }
        self.arm_replace = true;
        self.note_host_lost(HostLoss::Silent);
    }

    /// Respawns when the host is gone. Retries the OS lock while it is down.
    /// Neither result is Unlocked.
    pub fn poll_host(&mut self, now: Instant, process_alive: bool) -> HostAction {
        self.expire_backoff(now);
        #[cfg(windows)]
        if crate::windows::chain_running() {
            return HostAction::Hold;
        }
        let stale = self
            .last_beat
            .is_some_and(|last| now.saturating_duration_since(last) >= SILENCE);
        // Death while `Locked` fails closed even when `HostReady` never
        // arrived. The hooks are not in, and a respawn loop must not leave
        // the public name on `Arming`.
        if !process_alive && matches!(self.controller.state(), LockState::Locked { .. }) {
            self.note_host_lost(HostLoss::Exited);
        } else if self.host_ready && (!process_alive || stale) {
            self.note_host_lost(if process_alive {
                HostLoss::Silent
            } else {
                HostLoss::Exited
            });
        }
        if !self.host_ready
            && self.arm_deadline.is_some_and(|due| now >= due)
            && matches!(
                self.controller.state(),
                LockState::Locked { .. }
                    | LockState::Arming { .. }
                    | LockState::FailingClosed { .. }
            )
        {
            self.arm_replace = true;
            self.note_host_lost(HostLoss::Silent);
        }
        // A live host waits out the OS-lock chain. A dead host, and a host that
        // missed HostReady, still fail closed.
        #[cfg(windows)]
        if process_alive && !self.arm_replace && crate::windows::chain_running() {
            return HostAction::Hold;
        }
        // A dead Lock Host is replaced. While the session is still locked this
        // is the emergency recovery. After a normal unlock the replacement
        // stays idle until the next Lock.
        if !process_alive
            || self.arm_replace
            || (self.controller.recovery_due() && !self.host_ready)
        {
            return self.respawn(now);
        }
        if self.os_retry_due(now) {
            self.retry_os_lock();
            return HostAction::RetryLock;
        }
        HostAction::Hold
    }

    fn note_lock_armed(&mut self) {
        if self.host_ready || !self.controller.platform().awaits_host() {
            return;
        }
        if !matches!(
            self.controller.state(),
            LockState::Locked { .. } | LockState::Arming { .. }
        ) {
            return;
        }
        self.arm_deadline = Some(Instant::now() + ARM_READY_LIMIT);
    }

    fn respawn(&mut self, now: Instant) -> HostAction {
        self.arm_replace = false;
        if self.controller.recovery_due() {
            self.controller.acknowledge_recovery();
        }
        let arm = self.session_needs_a_host();
        if arm && self.controller.platform().awaits_host() {
            self.arm_deadline = Some(now + ARM_READY_LIMIT);
        }
        HostAction::Respawn { arm }
    }

    fn os_retry_due(&mut self, now: Instant) -> bool {
        if !self.controller.os_lock_unavailable()
            || !matches!(self.controller.state(), LockState::FailingClosed { .. })
        {
            return false;
        }
        match self.next_os_retry {
            None => {
                self.next_os_retry = Some(now + OS_LOCK_RETRY);
                false
            }
            Some(due) if now >= due => {
                self.next_os_retry = Some(now + OS_LOCK_RETRY);
                true
            }
            Some(_) => false,
        }
    }

    fn retry_os_lock(&mut self) {
        let ready = self.host_ready;
        self.controller.handle(Event::HostSilent);
        if ready {
            self.host_ready = true;
            self.controller.acknowledge_recovery();
        }
    }

    fn decide_secret(&mut self, method: &str, secret: Secret) -> ServiceToHost {
        self.expire_backoff(Instant::now());
        let method_id = MethodId::new(method);
        if method == MethodId::os_password().as_str() {
            return self.decide_password(secret);
        }
        let backoff = self.controller.backoff_delay();
        if !backoff.is_zero() {
            self.controller.handle(Event::SubmitSecret {
                method: method_id,
                secret,
            });
            return self.prompt_refused();
        }
        if method != MethodId::softlock_pin().as_str() {
            return self.note_rejected(method_id, secret);
        }
        let matched = self
            .pin_hash
            .as_deref()
            .is_some_and(|hash| verify_softlock_pin(&secret, hash) == Verdict::Verified);
        if matched && self.grant_allowed() {
            drop(secret);
            let Some(stored) = self.launch.take() else {
                return self.prompt_refused();
            };
            let mut bytes = *stored.as_bytes();
            // AdoptLaunchNonce followed by Verified always matches. Both
            // events carry these same bytes, the nonce just taken from
            // `self.launch`. That pair is not the gate. The gate already
            // ran: `matches_launch` compared every private message with
            // `eq_ct`, and Argon2 accepted the PIN before this nonce was
            // adopted.
            self.controller.handle(Event::AdoptLaunchNonce {
                nonce: LaunchNonce::from_bytes(bytes),
            });
            self.controller.handle(Event::Verified {
                nonce: LaunchNonce::from_bytes(bytes),
            });
            bytes.zeroize();
            self.backoff_deadline = None;
            audit("unlock", &[("method", "softlock_pin")]);
            // The host is still up until it reads Disarm and removes its hooks.
            // Clearing the launch flag here must not look like a lost host, or
            // the supervisor kills the process before that Disarm is applied.
            self.controller.acknowledge_recovery();
            self.host_ready = false;
            return ServiceToHost::Disarm;
        }
        if matched {
            drop(secret);
            return self.prompt_refused();
        }
        self.note_rejected(method_id, secret)
    }

    fn decide_password(&mut self, secret: Secret) -> ServiceToHost {
        // OsLocked and StayOsLocked must not spend a Windows bad-password
        // count. Refuse before the policy read, the account read, the stamp,
        // and LogonUser.
        if !self.grant_allowed() {
            drop(secret);
            audit(
                "unlock",
                &[("method", "os_password"), ("result", "rejected")],
            );
            return self.password_prompt(false);
        }
        let policy = self.lockout_policy();
        let now = crate::clock::password_clock();
        if self.password_off.is_some() || self.journal_block_holds(policy, now) {
            drop(secret);
            let code = self
                .password_off
                .map(|code| code.to_string())
                .unwrap_or_else(|| "journal".to_string());
            audit(
                "unlock",
                &[
                    ("method", "os_password"),
                    ("result", "exhausted"),
                    ("code", code.as_str()),
                ],
            );
            return self.password_prompt(true);
        }
        let gate = softlock_core::password_gate(&self.password_attempts, policy, now);
        if !gate.allow {
            drop(secret);
            let result = if gate.exhausted {
                "exhausted"
            } else {
                "waiting"
            };
            audit("unlock", &[("method", "os_password"), ("result", result)]);
            return self.password_prompt(gate.exhausted);
        }
        // The account's own bad-password count includes failures from the
        // sign-in screen, RDP, and other programs. Refuse before LogonUser
        // when one more failure would reach the threshold, or when the read
        // fails. A failed read is not treated as zero.
        #[cfg(windows)]
        if !crate::password::account_allows_logon(policy) {
            drop(secret);
            audit(
                "unlock",
                &[
                    ("method", "os_password"),
                    ("result", "exhausted"),
                    ("reason", "account"),
                ],
            );
            return self.password_prompt(true);
        }
        if !crate::password_shape::password_accepted_shape(secret.expose()) {
            drop(secret);
            audit(
                "unlock",
                &[("method", "os_password"), ("result", "rejected")],
            );
            return self.password_prompt(false);
        }
        // Commit the failure before the logon call. A crash during LogonUser
        // then still counts. A save that does not land refuses the call.
        if self.password_attempts.len() < 1_000 {
            self.password_attempts.push(softlock_core::PasswordStamp {
                tick: now.tick.max(1),
                wall_ms: now.wall_ms.max(1),
            });
        }
        if self.persist_password_attempts().is_err() {
            drop(secret);
            audit(
                "unlock",
                &[
                    ("method", "os_password"),
                    ("result", "exhausted"),
                    ("reason", "journal"),
                ],
            );
            return self.password_prompt(true);
        }
        let outcome = {
            #[cfg(windows)]
            {
                #[cfg(test)]
                PASSWORD_LOGON_CALLS.fetch_add(1, Ordering::SeqCst);
                crate::password::verify_session_password(&secret)
            }
            #[cfg(not(windows))]
            {
                let _ = &secret;
                #[cfg(test)]
                PASSWORD_LOGON_CALLS.fetch_add(1, Ordering::SeqCst);
                PasswordLogon::Failed(1326)
            }
        };
        drop(secret);
        match outcome {
            PasswordLogon::Verified => self.finish_verified_password(),
            PasswordLogon::Mismatch => {
                self.undo_pending_stamp();
                audit(
                    "unlock",
                    &[("method", "os_password"), ("result", "rejected")],
                );
                self.password_prompt(false)
            }
            PasswordLogon::Failed(code) => {
                let code_text = code.to_string();
                if code == 1326 {
                    audit(
                        "unlock",
                        &[
                            ("method", "os_password"),
                            ("result", "rejected"),
                            ("code", code_text.as_str()),
                        ],
                    );
                    let after = softlock_core::password_gate(&self.password_attempts, policy, now);
                    self.password_prompt(after.exhausted)
                } else if password_path_off(code) {
                    self.undo_pending_stamp();
                    self.password_off = Some(code);
                    audit(
                        "unlock",
                        &[
                            ("method", "os_password"),
                            ("result", "off"),
                            ("code", code_text.as_str()),
                        ],
                    );
                    self.password_prompt(true)
                } else {
                    // The stamp stays. An unknown failure may still have
                    // counted, and the code is the only thing logged.
                    audit(
                        "unlock",
                        &[
                            ("method", "os_password"),
                            ("result", "rejected"),
                            ("code", code_text.as_str()),
                        ],
                    );
                    let after = softlock_core::password_gate(&self.password_attempts, policy, now);
                    self.password_prompt(after.exhausted)
                }
            }
        }
    }

    fn journal_block_holds(
        &self,
        policy: softlock_core::LockoutPolicy,
        now: softlock_core::ClockSample,
    ) -> bool {
        let Some(stamp) = self.password_journal_block else {
            return false;
        };
        let window = if policy.window.is_zero() {
            softlock_core::unreadable_lockout_policy().window
        } else {
            policy.window
        };
        softlock_core::stamp_inside_window(stamp, window, now)
    }

    fn undo_pending_stamp(&mut self) {
        self.password_attempts.pop();
        let _ = self.persist_password_attempts();
    }

    fn lockout_policy(&self) -> softlock_core::LockoutPolicy {
        #[cfg(test)]
        LOCKOUT_POLICY_READS.fetch_add(1, Ordering::SeqCst);
        #[cfg(windows)]
        {
            crate::password::read_lockout_policy()
        }
        #[cfg(not(windows))]
        {
            softlock_core::unreadable_lockout_policy()
        }
    }

    fn persist_password_attempts(&mut self) -> Result<(), &'static str> {
        #[cfg(windows)]
        {
            let attempts = self.password_attempts.clone();
            let Some(engine) = self.controller.platform_mut().settings_mut() else {
                return Err("journal");
            };
            engine.store_password_attempts(&attempts)
        }
        #[cfg(not(windows))]
        {
            Err("journal")
        }
    }

    fn password_prompt(&self, exhausted: bool) -> ServiceToHost {
        ServiceToHost::PromptResult {
            accepted: false,
            backoff_ms: 0,
            password_path: true,
            password_exhausted: exhausted,
        }
    }

    fn note_rejected(&mut self, method: MethodId, secret: Secret) -> ServiceToHost {
        self.controller
            .handle(Event::SubmitSecret { method, secret });
        self.remember_backoff();
        self.prompt_refused()
    }

    fn prompt_refused(&self) -> ServiceToHost {
        ServiceToHost::PromptResult {
            accepted: false,
            backoff_ms: self.backoff_remaining_ms(),
            password_path: false,
            password_exhausted: false,
        }
    }

    /// The controller clock does not advance, so its delay stays at the full
    /// wait. The host is told the time left on the monotonic deadline.
    fn backoff_remaining_ms(&self) -> u64 {
        let left = match self.backoff_deadline {
            Some(due) => due.saturating_duration_since(Instant::now()),
            None => self.controller.backoff_delay(),
        };
        u64::try_from(left.as_millis()).unwrap_or(u64::MAX)
    }

    fn remember_backoff(&mut self) {
        let delay = self.controller.backoff_delay();
        self.backoff_deadline = if delay.is_zero() {
            None
        } else {
            Some(Instant::now() + delay)
        };
        self.persist_backoff();
    }

    fn persist_backoff(&mut self) {
        #[cfg(windows)]
        {
            let failures = self.controller.failure_count();
            let delay_ms = u64::try_from(self.controller.backoff_delay().as_millis()).unwrap_or(0);
            let written = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
            let until = written.saturating_add(delay_ms);
            let wall = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
                .unwrap_or(0);
            let Some(engine) = self.controller.platform_mut().settings_mut() else {
                return;
            };
            if engine
                .store_backoff(failures, until, written, wall)
                .is_err()
            {
                audit("backoff", &[("result", "kept"), ("reason", "journal")]);
            }
        }
    }

    fn expire_backoff(&mut self, now: Instant) {
        if self.controller.backoff_delay().is_zero() {
            self.backoff_deadline = None;
            return;
        }
        if self.backoff_deadline.is_some_and(|due| now >= due) {
            self.backoff_deadline = None;
            self.controller.handle(Event::BackoffElapsed);
        }
    }

    fn grant_allowed(&self) -> bool {
        matches!(self.controller.state(), LockState::Locked { .. })
            || (self.controller.os_lock_unavailable()
                && matches!(self.controller.state(), LockState::FailingClosed { .. }))
    }

    /// A correct password disarms only when [`Self::grant_allowed`] is true.
    /// `OsLocked` and `StayOsLocked` are refused here, before `Verified` is
    /// delivered, so the disconnect guard is not bypassed.
    fn finish_verified_password(&mut self) -> ServiceToHost {
        if !self.grant_allowed() {
            self.undo_pending_stamp();
            audit(
                "unlock",
                &[("method", "os_password"), ("result", "rejected")],
            );
            return self.password_prompt(false);
        }
        let kept = self.password_attempts.clone();
        self.password_attempts.clear();
        self.password_journal_block = None;
        self.password_off = None;
        if self.persist_password_attempts().is_err() {
            self.password_attempts = kept;
            audit(
                "unlock",
                &[
                    ("method", "os_password"),
                    ("result", "rejected"),
                    ("reason", "journal"),
                ],
            );
            return self.password_prompt(false);
        }
        let Some(stored) = self.launch.take() else {
            audit(
                "unlock",
                &[("method", "os_password"), ("result", "rejected")],
            );
            return self.password_prompt(false);
        };
        let mut bytes = *stored.as_bytes();
        self.controller.handle(Event::AdoptLaunchNonce {
            nonce: LaunchNonce::from_bytes(bytes),
        });
        self.controller.handle(Event::Verified {
            nonce: LaunchNonce::from_bytes(bytes),
        });
        bytes.zeroize();
        self.backoff_deadline = None;
        audit("unlock", &[("method", "os_password"), ("result", "ok")]);
        self.controller.acknowledge_recovery();
        self.host_ready = false;
        ServiceToHost::Disarm
    }

    fn matches_launch(&self, presented: &LaunchNonce) -> bool {
        self.launch
            .as_ref()
            .is_some_and(|expected| expected.eq_ct(presented))
    }

    fn set_pin(&mut self, role: Role, pin: &Secret) -> ResponseKind {
        if role != Role::App {
            audit("pin-set", &[("result", "unauthorized")]);
            return ResponseKind::Unauthorized;
        }
        if !self.confirmed_sensitive && !self.dev_pin {
            audit("pin-set", &[("result", "needs-confirmation")]);
            return ResponseKind::NeedsConfirmation {
                fields: vec!["unlock".to_string()],
            };
        }
        if !matches!(self.controller.state(), LockState::Unlocked) {
            audit("pin-set", &[("result", "locked")]);
            return ResponseKind::Locked;
        }
        self.confirmed_sensitive = false;
        match hash_softlock_pin(pin) {
            Ok(hash) => {
                let store = crate::secrets::PinStore::in_dir(&pin_directory());
                if let Err(error) = store.save(&hash) {
                    let reason = if error.to_string().contains("LocalSystem") {
                        "localsystem"
                    } else {
                        "io"
                    };
                    audit("pin-set", &[("result", "rejected"), ("reason", reason)]);
                    return ResponseKind::Unsupported;
                }
                let _ = store.save_reveal_pin(pin.expose());
                self.pin_hash = Some(hash);
                audit("pin-set", &[("result", "stored")]);
                ResponseKind::Ok
            }
            Err(_) => {
                audit("pin-set", &[("result", "rejected")]);
                ResponseKind::Unsupported
            }
        }
    }

    fn reveal_pin(&mut self, role: Role) -> ResponseKind {
        if role != Role::App {
            audit("pin-reveal", &[("result", "unauthorized")]);
            return ResponseKind::Unauthorized;
        }
        if !self.confirmed_sensitive && !self.dev_pin {
            audit("pin-reveal", &[("result", "needs-confirmation")]);
            return ResponseKind::NeedsConfirmation {
                fields: vec!["unlock".to_string()],
            };
        }
        if !matches!(self.controller.state(), LockState::Unlocked) {
            audit("pin-reveal", &[("result", "locked")]);
            return ResponseKind::Locked;
        }
        self.confirmed_sensitive = false;
        match crate::secrets::PinStore::in_dir(&pin_directory()).load_reveal_pin() {
            Ok(Some(pin)) => {
                audit("pin-reveal", &[("result", "ok")]);
                ResponseKind::RevealedPin { pin }
            }
            Ok(None) => {
                audit("pin-reveal", &[("result", "absent")]);
                ResponseKind::Invalid {
                    errors: vec![
                        "No viewable PIN is saved yet. Set a new PIN to enable viewing it."
                            .to_string(),
                    ],
                }
            }
            Err(_) => {
                audit("pin-reveal", &[("result", "io-error")]);
                ResponseKind::Unsupported
            }
        }
    }

    fn clear_pin(&mut self, role: Role) -> ResponseKind {
        if role != Role::App {
            return ResponseKind::Unauthorized;
        }
        if !self.confirmed_sensitive && !self.dev_pin {
            return ResponseKind::NeedsConfirmation {
                fields: vec!["unlock".to_string()],
            };
        }
        if !matches!(self.controller.state(), LockState::Unlocked) {
            return ResponseKind::Locked;
        }
        self.confirmed_sensitive = false;
        match crate::secrets::PinStore::in_dir(&pin_directory()).remove() {
            Ok(()) => {
                self.pin_hash = None;
                audit("pin-cleared", &[("result", "stored")]);
                ResponseKind::Ok
            }
            Err(error) => {
                let reason = if error.to_string().contains("LocalSystem") {
                    "localsystem"
                } else {
                    "io"
                };
                audit("pin-cleared", &[("result", "rejected"), ("reason", reason)]);
                ResponseKind::Unsupported
            }
        }
    }

    fn check_update(&self, role: Role) -> ResponseKind {
        if role != Role::App {
            audit("update-check", &[("result", "unauthorized")]);
            return ResponseKind::Unauthorized;
        }
        if !matches!(self.controller.state(), LockState::Unlocked) {
            audit("update-check", &[("result", "locked")]);
            return ResponseKind::Locked;
        }
        audit("update-check", &[("result", "up-to-date")]);
        ResponseKind::UpToDate
    }

    #[allow(clippy::too_many_arguments)]
    fn install_update(
        &self,
        role: Role,
        version: &str,
        confirm_downgrade: bool,
        manifest_json: Option<&str>,
        manifest_sig: Option<&str>,
        artifact_path: Option<&str>,
        artifact_sig: Option<&str>,
    ) -> ResponseKind {
        if role != Role::App {
            audit("update-install", &[("result", "unauthorized")]);
            return ResponseKind::Unauthorized;
        }
        if !matches!(self.controller.state(), LockState::Unlocked) {
            audit("update-install", &[("result", "locked")]);
            return ResponseKind::Locked;
        }
        let (Some(manifest_json), Some(manifest_sig), Some(artifact_path)) =
            (manifest_json, manifest_sig, artifact_path)
        else {
            audit("update-install", &[("result", "missing-bundle")]);
            return ResponseKind::Invalid {
                errors: vec!["missing update manifest or artifact".to_string()],
            };
        };
        let channel = self.controller.config_update_channel();
        match self.updater.verify_and_install(
            channel,
            version,
            confirm_downgrade,
            manifest_json,
            manifest_sig,
            Path::new(artifact_path),
            artifact_sig,
        ) {
            Ok(_) => {
                audit("update-install", &[("result", "installing")]);
                ResponseKind::Installing
            }
            Err(err) => {
                audit("update-install", &[("result", "refused")]);
                ResponseKind::Invalid { errors: vec![err] }
            }
        }
    }

    fn remember_lock(&mut self, source: LockSource, note: Option<&str>) {
        self.password_off = None;
        let noted = if note.is_some() { "yes" } else { "no" };
        let len = note.map(str::len).unwrap_or(0);
        self.note_len = note.map(str::len);
        let len_text = len.to_string();
        audit(
            "lock",
            &[
                ("source", source_name(source)),
                ("noted", noted),
                ("noted_len", &len_text),
            ],
        );
    }

    fn response(&self) -> ResponseKind {
        let response = self
            .controller
            .last_response()
            .cloned()
            .unwrap_or(ResponseKind::Unsupported);
        match response {
            ResponseKind::Status {
                state,
                lock_source,
                guard,
                overlay,
                last_fallback,
                disk_encryption,
                fail_closed_acknowledged,
                ..
            } => ResponseKind::Status {
                state: self.public_state(state),
                lock_source,
                guard,
                overlay,
                last_fallback,
                service_version: Some(env!("CARGO_PKG_VERSION").to_string()),
                last_self_check_utc_ms: Some(self.last_self_check_utc_ms),
                disk_encryption,
                fail_closed_acknowledged,
            },
            ResponseKind::Hello {
                service_version,
                state,
                capabilities,
            } => ResponseKind::Hello {
                service_version,
                state: self.public_state(state),
                capabilities,
            },
            other => other,
        }
    }
}

/// A client outside the active console session is not a Lock Client.
pub fn admit_client(client_session: u32, console_session: u32) -> bool {
    client_session != 0 && client_session != u32::MAX && client_session == console_session
}

pub fn image_is_inside(image: &Path, install_dir: &Path) -> bool {
    let image: Vec<_> = image.components().collect();
    let install: Vec<_> = install_dir.components().collect();
    image.len() > install.len() && image[..install.len()] == install[..]
}

pub fn role_for_image(image: &Path, install_dir: &Path) -> Role {
    if image_is_inside(image, install_dir) {
        Role::App
    } else {
        Role::LockClient
    }
}

pub fn dev_pin_allowed() -> bool {
    cfg!(debug_assertions)
}

pub fn pin_directory() -> PathBuf {
    if let Some(dir) = test_path("SOFTLOCK_PIN_DIR") {
        return dir;
    }
    service_data_directory()
}

/// The LocalSystem data directory (or custom storage path configured during
/// MSI installation). A standard user cannot create or modify it.
/// Ignores the test override so service start verifies this directory before
/// any log write.
pub fn service_data_directory() -> PathBuf {
    #[cfg(windows)]
    if let Some(configured) = configured_installer_data_dir() {
        return configured;
    }
    default_pin_directory()
}

#[cfg(windows)]
fn configured_installer_data_dir() -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW,
    };
    use windows::core::PCWSTR;

    let subkey: Vec<u16> = format!("Software\\{}\\Installer", softlock_core::SERVICE_NAME)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let value_name: Vec<u16> = "DataDir".encode_utf16().chain(std::iter::once(0)).collect();
    let mut hkey = HKEY::default();
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
    };
    if opened.is_err() {
        return None;
    }
    let mut kind = REG_VALUE_TYPE(0);
    let mut bytes_len: u32 = 0;
    let probe = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut bytes_len),
        )
    };
    if probe.is_err() || kind != REG_SZ || !(4..=4096).contains(&bytes_len) {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return None;
    }
    let mut buf = vec![0u16; (bytes_len as usize).div_ceil(2)];
    let mut read_len = bytes_len;
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr().cast::<u8>()),
            Some(&mut read_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if res.is_err() {
        return None;
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let raw = OsString::from_wide(&buf[..nul]);
    let path = PathBuf::from(raw);
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return None;
    }
    Some(path)
}

#[cfg(windows)]
fn default_pin_directory() -> PathBuf {
    system_directory()
        .join("config")
        .join("systemprofile")
        .join("AppData")
        .join("Local")
        .join(softlock_core::SERVICE_NAME)
}

#[cfg(windows)]
fn system_directory() -> PathBuf {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buffer = [0u16; 260];
    let length = unsafe { GetSystemDirectoryW(Some(&mut buffer[..])) } as usize;
    if length == 0 || length >= buffer.len() {
        PathBuf::from(r"C:\Windows\System32")
    } else {
        PathBuf::from(OsString::from_wide(&buffer[..length]))
    }
}

#[cfg(not(windows))]
fn default_pin_directory() -> PathBuf {
    PathBuf::from("/tmp").join(softlock_core::SERVICE_NAME)
}

pub fn log_path() -> PathBuf {
    if let Some(path) = test_path("SOFTLOCK_LOG") {
        return path;
    }
    pin_directory().join("service.log")
}

pub fn pipe_path() -> String {
    if let Some(path) = test_path("SOFTLOCK_PIPE") {
        return path.to_string_lossy().to_string();
    }
    softlock_core::pipe_name()
}

pub(crate) fn test_path(name: &str) -> Option<PathBuf> {
    #[cfg(feature = "simulated-physical")]
    {
        if let Ok(path) = std::env::var(name) {
            return Some(PathBuf::from(path));
        }
    }
    #[cfg(all(
        windows,
        feature = "live-fail-closed",
        not(feature = "simulated-physical")
    ))]
    if crate::windows::live_hooks_allowed()
        && let Ok(path) = std::env::var(name)
    {
        return Some(PathBuf::from(path));
    }
    let _ = name;
    None
}

pub fn stub_os_lock() -> bool {
    #[cfg(feature = "simulated-physical")]
    {
        // `1` and `fail` make the host report failure. `succeed` makes the
        // host report a confirmed lock. None of them may call LockWorkStation
        // or disconnect the console from this process.
        matches!(
            std::env::var("SOFTLOCK_STUB_OS_LOCK").ok().as_deref(),
            Some("1" | "fail" | "succeed")
        )
    }
    #[cfg(not(feature = "simulated-physical"))]
    {
        false
    }
}

#[cfg(test)]
mod host_ready_tests {
    use softlock_core::{
        Event, HostToService, Journal, LaunchNonce, LockSource, LockState, RequestKind,
        ResponseKind, Role, Secret, ServiceToHost, StateName,
    };

    use std::sync::atomic::Ordering;
    use std::time::Instant;

    use super::{Authority, HostAction, HostLoss};
    use crate::platform::{ARM_READY_LIMIT, ArmWait, OsLock, ServicePlatform};

    fn lock_hotkey(authority: &mut Authority) -> ResponseKind {
        authority.handle_public(
            Role::App,
            RequestKind::Lock {
                source: LockSource::Hotkey,
                note: None,
            },
        )
    }

    fn status_state(authority: &mut Authority) -> StateName {
        match authority.handle_public(Role::App, RequestKind::GetStatus) {
            ResponseKind::Status { state, .. } => state,
            other => panic!("GetStatus returned {other:?}"),
        }
    }

    fn hello_state(authority: &mut Authority) -> StateName {
        match authority.handle_public(
            Role::App,
            RequestKind::Hello {
                client_version: "0".to_string(),
            },
        ) {
            ResponseKind::Hello { state, .. } => state,
            other => panic!("Hello returned {other:?}"),
        }
    }

    #[test]
    fn forged_host_ready_leaves_the_host_not_ready() {
        let mut authority = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        let nonce = authority.issue_launch_nonce().expect("nonce");
        let response = authority.handle_public(
            Role::App,
            RequestKind::Lock {
                source: LockSource::App,
                note: None,
            },
        );
        assert_eq!(response, ResponseKind::Accepted);
        assert!(
            !authority.host_ready(),
            "the host was ready before HostReady"
        );
        let mut bytes = *nonce.as_bytes();
        bytes[0] ^= 0xff;
        let forged = LaunchNonce::from_bytes(bytes);
        let error = authority
            .accept_host(HostToService::HostReady {
                monitors: 2,
                nonce: forged,
            })
            .expect_err("forged HostReady was accepted");
        assert_eq!(error, super::HostFault::ForgedNonce);
        assert!(!authority.host_ready(), "a forged HostReady armed the host");
        assert!(matches!(authority.state(), LockState::Locked { .. }));
        authority
            .accept_host(HostToService::HostReady { monitors: 2, nonce })
            .expect("the real HostReady still arms");
        assert!(authority.host_ready());
    }

    /// A desktop lock marks the arm slot and the controller enters `Locked`
    /// so a lost host still fails closed. Callers are told `Arming` until
    /// `HostReady`, which the Lock Host sends only after its hooks are in.
    #[test]
    fn locked_is_not_reported_until_the_host_hooks_are_in() {
        let mut bare = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        let _ = bare.issue_launch_nonce().expect("nonce");
        assert_eq!(lock_hotkey(&mut bare), ResponseKind::Accepted);
        assert_eq!(bare.state_name(), StateName::Locked);
        assert_eq!(status_state(&mut bare), StateName::Locked);

        let mut platform = ServicePlatform::new(OsLock::Fails);
        platform.set_arm_wait(ArmWait::new());
        let mut authority = Authority::new(platform, true);
        let nonce = authority.issue_launch_nonce().expect("nonce");
        assert_eq!(lock_hotkey(&mut authority), ResponseKind::Accepted);
        assert!(
            matches!(authority.state(), LockState::Locked { .. }),
            "the controller left Locked before the host was ready"
        );
        assert!(authority.session_needs_a_host());
        assert_eq!(authority.state_name(), StateName::Arming);
        assert_eq!(status_state(&mut authority), StateName::Arming);
        assert_eq!(hello_state(&mut authority), StateName::Arming);
        authority
            .accept_host(HostToService::HostReady { monitors: 1, nonce })
            .expect("host ready");
        assert!(authority.host_ready());
        assert_eq!(authority.state_name(), StateName::Locked);
        assert_eq!(status_state(&mut authority), StateName::Locked);
        assert_eq!(hello_state(&mut authority), StateName::Locked);
    }

    #[test]
    fn host_loss_before_ready_still_fails_closed() {
        let mut platform = ServicePlatform::new(OsLock::Fails);
        platform.set_arm_wait(ArmWait::new());
        let mut authority = Authority::new(platform, true);
        let _ = authority.issue_launch_nonce().expect("nonce");
        assert_eq!(lock_hotkey(&mut authority), ResponseKind::Accepted);
        assert_eq!(authority.state_name(), StateName::Arming);
        authority.note_host_lost(HostLoss::GuardDown);
        assert!(matches!(authority.state(), LockState::FailingClosed { .. }));
        assert_ne!(authority.state_name(), StateName::Unlocked);
        assert_ne!(authority.state_name(), StateName::Locked);
    }

    /// The host process is gone before `HostReady`. `poll_host` has to fail
    /// closed on that death, not only after the hooks were reported in.
    #[test]
    fn a_dead_host_before_ready_fails_closed() {
        let mut platform = ServicePlatform::new(OsLock::Fails);
        let wait = ArmWait::new();
        platform.set_arm_wait(wait.clone());
        let mut authority = Authority::new(platform, true);
        let _ = authority.issue_launch_nonce().expect("nonce");
        assert_eq!(lock_hotkey(&mut authority), ResponseKind::Accepted);
        assert_eq!(authority.state_name(), StateName::Arming);
        assert!(wait.is_waiting());
        let action = authority.poll_host(Instant::now(), false);
        assert!(
            matches!(authority.state(), LockState::FailingClosed { .. }),
            "a dead host before HostReady stayed {:?}",
            authority.state()
        );
        assert_ne!(authority.state_name(), StateName::Arming);
        assert_ne!(authority.state_name(), StateName::Unlocked);
        assert!(
            authority.os_lock_attempts() >= 1,
            "the OS lock was not requested"
        );
        assert!(!wait.is_waiting(), "the arm slot stayed waiting");
        assert_eq!(action, HostAction::Respawn { arm: true });
    }

    /// The host stays up and never sends `HostReady`. The arm deadline has to
    /// fail closed instead of leaving the public name on `Arming`.
    #[test]
    fn a_host_that_never_readies_fails_closed() {
        let mut platform = ServicePlatform::new(OsLock::Fails);
        let wait = ArmWait::new();
        platform.set_arm_wait(wait.clone());
        let mut authority = Authority::new(platform, true);
        let _ = authority.issue_launch_nonce().expect("nonce");
        assert_eq!(lock_hotkey(&mut authority), ResponseKind::Accepted);
        let started = Instant::now();
        assert_eq!(authority.poll_host(started, true), HostAction::Hold);
        assert_eq!(authority.state_name(), StateName::Arming);
        assert!(wait.is_waiting());
        let action = authority.poll_host(started + ARM_READY_LIMIT, true);
        assert!(
            matches!(
                authority.state(),
                LockState::FailingClosed {
                    reason: softlock_core::FailReason::HeartbeatMissed
                }
            ),
            "a missed HostReady stayed {:?}",
            authority.state()
        );
        assert_ne!(authority.state_name(), StateName::Arming);
        assert_ne!(authority.state_name(), StateName::Unlocked);
        assert!(
            authority.os_lock_attempts() >= 1,
            "the OS lock was not requested"
        );
        assert!(!wait.is_waiting(), "the arm slot stayed waiting");
        assert_eq!(action, HostAction::Respawn { arm: true });
    }

    #[test]
    fn a_correct_password_while_os_locked_is_refused() {
        let mut authority = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        let mut journal = Journal::empty();
        journal.mark_os_held();
        authority.notify(Event::ServiceStarted {
            journal,
            session_active: false,
        });
        assert!(matches!(authority.state(), LockState::OsLocked { .. }));
        assert!(!authority.grant_allowed());
        authority
            .password_attempts
            .push(softlock_core::PasswordStamp {
                tick: 1,
                wall_ms: 1,
            });
        let reply = authority.finish_verified_password();
        assert!(
            !matches!(reply, ServiceToHost::Disarm),
            "a correct password disarmed from OsLocked"
        );
        assert!(
            matches!(authority.state(), LockState::OsLocked { .. }),
            "OsLocked changed after a correct password"
        );
        assert!(
            authority.password_attempts.is_empty(),
            "the refused password kept a stamp"
        );
        assert!(!authority.returned_to_unlocked());
    }

    #[test]
    fn os_locked_password_writes_no_stamp_and_does_not_log_on() {
        let mut authority = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        let mut journal = Journal::empty();
        journal.mark_os_held();
        authority.notify(Event::ServiceStarted {
            journal,
            session_active: false,
        });
        assert!(matches!(authority.state(), LockState::OsLocked { .. }));
        let logons = super::PASSWORD_LOGON_CALLS.load(Ordering::SeqCst);
        let reads = super::LOCKOUT_POLICY_READS.load(Ordering::SeqCst);
        let reply = authority.decide_password(Secret::new(b"correct-horse"));
        assert!(
            matches!(
                reply,
                ServiceToHost::PromptResult {
                    accepted: false,
                    password_path: true,
                    ..
                }
            ),
            "an OsLocked password was not refused at the prompt"
        );
        assert!(
            authority.password_attempts.is_empty(),
            "OsLocked wrote a password stamp"
        );
        assert_eq!(
            super::PASSWORD_LOGON_CALLS.load(Ordering::SeqCst),
            logons,
            "OsLocked called LogonUser"
        );
        assert_eq!(
            super::LOCKOUT_POLICY_READS.load(Ordering::SeqCst),
            reads,
            "OsLocked read the lockout policy"
        );
        assert!(matches!(authority.state(), LockState::OsLocked { .. }));
    }
}

#[cfg(test)]
mod startup_config_tests {
    use super::Authority;
    use crate::platform::{OsLock, ServicePlatform};
    use softlock_core::{RequestKind, ResponseKind, Role};

    fn authority_in(dir: &std::path::Path) -> Authority {
        let mut authority = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        authority.set_config_dir(dir.to_path_buf());
        authority
    }

    #[test]
    fn a_valid_startup_file_becomes_the_effective_config() {
        let dir = std::env::temp_dir().join(format!("sl-start-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let mut authority = authority_in(&dir);
        authority
            .load_existing_config("schema_version = 1\n[lock]\nhotkey = \"Ctrl+Alt+Shift+K\"\n");
        let ResponseKind::Config { toml, revision } =
            authority.handle_public(Role::App, RequestKind::GetConfig)
        else {
            panic!("config");
        };
        assert!(toml.contains("Ctrl+Alt+Shift+K"), "{toml}");
        assert_eq!(revision, 1, "startup load consumed the base revision");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_invalid_startup_file_keeps_the_defaults_and_is_reported() {
        let dir = std::env::temp_dir().join(format!("sl-start-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let mut authority = authority_in(&dir);
        authority.load_existing_config("schema_version = 1\n[lock]\nhotkey = \"nope\"\n");
        let ResponseKind::Config { toml, .. } =
            authority.handle_public(Role::App, RequestKind::GetConfig)
        else {
            panic!("config");
        };
        assert!(toml.contains("Ctrl+Alt+Shift+L"), "{toml}");
        assert!(!toml.contains("nope"), "{toml}");
        let errors = std::fs::read_to_string(dir.join(softlock_core::CONFIG_ERRORS_NAME))
            .expect("errors file");
        assert!(errors.contains("hotkey"), "{errors}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
