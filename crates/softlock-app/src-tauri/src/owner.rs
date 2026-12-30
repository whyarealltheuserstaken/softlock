//! Tray, global hotkey, and the public-pipe session. Windows only.
//!
//! Quit destroys this process. It does not talk to the Service Control Manager.

use std::fs::File;
use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use softlock_core::{LockSource, MAX_CONFIG_BYTES, RequestKind, ResponseKind, Secret};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{CloseHandle, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::CancelSynchronousIo;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
use windows::Win32::System::Threading::{GetCurrentThreadId, OpenThread, THREAD_TERMINATE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, GetWindowThreadProcessId, IDI_APPLICATION,
    LoadIconW, MF_GRAYED, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW,
    SendMessageW, SetForegroundWindow, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};
use windows::core::PCWSTR;

use crate::actions::{self, autostart_command, autostart_value_name};
use crate::client::{self, OwnerView, exchange, public_pipe_name, status_text, view_from_status};

const WM_TRAY: u32 = 0x8000;
const WM_REFRESH: u32 = 0x8001;
/// The settings command posts this. The window proc runs the same lock as the tray.
pub const WM_LOCK_APP: u32 = 0x8002;
const WM_REPLACE_HOTKEY: u32 = 0x8003;
const WM_SHOW_MAIN: u32 = 0x8004;
pub const CMD_LOCK: usize = 10;
pub const CMD_QUIT: usize = 11;
pub const CMD_HARD_LOCK: usize = 12;
pub const CMD_OPEN: usize = 13;

const HOTKEY_UNKNOWN: u8 = 0;
const HOTKEY_REGISTERED: u8 = 1;
const HOTKEY_FAILED: u8 = 2;

static VIEW: OnceLock<Mutex<OwnerView>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static QUIT: AtomicBool = AtomicBool::new(false);
static HOTKEY_STATE: AtomicU8 = AtomicU8::new(HOTKEY_UNKNOWN);
static HOTKEY_ERROR: AtomicU32 = AtomicU32::new(0);
static HOTKEY_LABEL: Mutex<String> = Mutex::new(String::new());
static AUTOSTART_CODE: AtomicU32 = AtomicU32::new(0);
static WATCH_THREAD: AtomicU32 = AtomicU32::new(0);
static STATUS_SEQ: AtomicU64 = AtomicU64::new(0);
static APP: OnceLock<AppHandle> = OnceLock::new();
static LOCK_WAKE: OnceLock<Sender<TrayAction>> = OnceLock::new();
static FALLBACK_NOTICE: Mutex<String> = Mutex::new(String::new());
static CONFIG_ERRORS: Mutex<String> = Mutex::new(String::new());
static CONFIG_OFFER: AtomicBool = AtomicBool::new(false);
static CONFIG_HOTKEY: Mutex<String> = Mutex::new(String::new());
static PENDING_CONFIG: Mutex<String> = Mutex::new(String::new());
static TAKEOVER_IDLE_LOCK: AtomicBool = AtomicBool::new(false);
static TAKEOVER_IDLE_MINUTES: AtomicU32 = AtomicU32::new(10);
static TAKEOVER_LID_CLOSE: AtomicBool = AtomicBool::new(false);
static LAST_AUTO_LOCK_MS: AtomicU64 = AtomicU64::new(0);
static OS_SESSION_LOCKED: AtomicBool = AtomicBool::new(false);

const TIMER_IDLE_CHECK: usize = 101;
const IDLE_CHECK_INTERVAL_MS: u32 = 5_000;
const AUTO_LOCK_COOLDOWN_MS: u64 = 30_000;
/// Standard Windows `GUID_LIDSWITCH_STATE_CHANGE` (`{BA3E0F4D-B817-4094-A2D1-D56379E6A0F3}`).
const GUID_LIDSWITCH_STATE_CHANGE: windows::core::GUID =
    windows::core::GUID::from_u128(0xBA3E0F4D_B817_4094_A2D1_D56379E6A0F3);

fn sync_takeover_from_toml(toml: &str) {
    if let Ok(cfg) = softlock_core::Config::parse(toml) {
        let takeover = &cfg.parsed().takeover;
        TAKEOVER_IDLE_LOCK.store(takeover.idle_lock, Ordering::Release);
        TAKEOVER_IDLE_MINUTES.store(
            u32::from(takeover.idle_minutes.clamp(1, 240)),
            Ordering::Release,
        );
        TAKEOVER_LID_CLOSE.store(takeover.lid_close, Ordering::Release);
    }
}

enum TrayAction {
    Lock(LockSource),
    HardLock,
}

fn owner_class_name() -> String {
    format!("{}-owner", softlock_core::SERVICE_ID)
}

fn ui_text(key: &str) -> String {
    actions::ui_text(key)
}

fn skip_autostart() -> bool {
    #[cfg(any(feature = "simulated-physical", feature = "live-fail-closed"))]
    {
        if std::env::var("SOFTLOCK_NO_AUTOSTART").ok().as_deref() == Some("1")
            && autostart_override_allowed()
        {
            return true;
        }
    }
    false
}

#[cfg(feature = "simulated-physical")]
fn autostart_override_allowed() -> bool {
    true
}

#[cfg(all(feature = "live-fail-closed", not(feature = "simulated-physical")))]
fn autostart_override_allowed() -> bool {
    softlock_windows::runner_may_lock().is_ok()
}

fn status_file_path() -> Option<String> {
    #[cfg(feature = "simulated-physical")]
    {
        std::env::var("SOFTLOCK_STATUS_FILE")
            .ok()
            .filter(|value| !value.is_empty())
    }
    #[cfg(not(feature = "simulated-physical"))]
    {
        None
    }
}

fn view_slot() -> &'static Mutex<OwnerView> {
    VIEW.get_or_init(|| Mutex::new(OwnerView::unknown()))
}

pub fn current_view() -> OwnerView {
    view_slot()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

pub fn run(app: Option<AppHandle>) -> i32 {
    if let Some(app) = app {
        let _ = APP.set(app);
    }
    if !skip_autostart() {
        ensure_autostart_uses_tray();
    }
    start_lock_worker();
    thread::spawn(watch_states);
    thread::spawn(watch_config_file);
    thread::spawn(watch_auto_updates);
    let code = window_loop();
    // The watch thread blocks in ReadFile until the next StateChanged. Cancelling
    // that read lets the process leave without joining it.
    QUIT.store(true, Ordering::Release);
    cancel_watch_read();
    if let Some(sender) = LOCK_WAKE.get() {
        let _ = sender.send(TrayAction::Lock(LockSource::Hotkey));
    }
    #[cfg(not(test))]
    if let Some(app) = APP.get() {
        app.exit(0);
    }
    code
}

pub fn request_quit() -> bool {
    let raw = WINDOW.load(Ordering::Acquire);
    let posted = if raw != 0 {
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
    } else {
        false
    };
    #[cfg(not(test))]
    if let Some(app) = APP.get() {
        app.exit(0);
    }
    posted
}

/// Same lock the settings button uses. The window proc only queues it.
pub fn lock_from_app() {
    enqueue_lock(LockSource::App);
}

static DECLINE_AT: AtomicU8 = AtomicU8::new(0);

/// Which line `decline_config` reached. The seam test reads this when the
/// call does not return.
#[cfg(any(feature = "simulated-physical", feature = "live-fail-closed"))]
pub fn decline_at() -> u8 {
    DECLINE_AT.load(Ordering::Relaxed)
}

pub fn decline_config() -> bool {
    // Same rule as accept: a locked session does not write the config file.
    // The service holds the DACL until the owner unlocks.
    DECLINE_AT.store(1, Ordering::Relaxed);
    if current_view().locked() {
        return false;
    }
    DECLINE_AT.store(2, Ordering::Relaxed);
    let effective = current_config();
    DECLINE_AT.store(3, Ordering::Relaxed);
    CONFIG_OFFER.store(false, Ordering::Release);
    *PENDING_CONFIG
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = String::new();
    DECLINE_AT.store(4, Ordering::Relaxed);
    if let Some(document) = effective
        && let Some(path) = profile_config_path()
        && !write_user_file(&path, &document)
    {
        return false;
    }
    DECLINE_AT.store(5, Ordering::Relaxed);
    publish_current();
    DECLINE_AT.store(6, Ordering::Relaxed);
    true
}

pub fn accept_config() -> bool {
    if current_view().locked() || !CONFIG_OFFER.load(Ordering::Acquire) {
        return false;
    }
    let pending = PENDING_CONFIG
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    if pending.is_empty() {
        return false;
    }
    match apply_document_and_register_with(
        pending,
        false,
        transact,
        || false,
        replace_registered_hotkey,
    ) {
        Ok(_) => {
            CONFIG_OFFER.store(false, Ordering::Release);
            *PENDING_CONFIG
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()) = String::new();
            *CONFIG_ERRORS
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()) = String::new();
            refresh_hotkey();
            publish_current();
            true
        }
        Err(errors) => {
            *CONFIG_ERRORS
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()) = errors.join("\n");
            publish_current();
            false
        }
    }
}

pub fn config_errors() -> String {
    CONFIG_ERRORS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

pub fn config_offer() -> bool {
    CONFIG_OFFER.load(Ordering::Acquire)
}

pub fn config_hotkey() -> String {
    let label = CONFIG_HOTKEY
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    if label.is_empty() {
        actions::hotkey_label("")
    } else {
        label
    }
}

fn update_settings_from_service() -> (softlock_core::UpdateChannel, bool) {
    current_config()
        .and_then(|doc| softlock_core::Config::parse(&doc).ok())
        .map(|cfg| (cfg.update_channel(), cfg.update_auto_check()))
        .unwrap_or((softlock_core::UpdateChannel::Stable, true))
}

pub fn update_state() -> crate::updater::UpdateStateDto {
    let (channel, auto_check) = update_settings_from_service();
    crate::updater::set_channel_state(channel, auto_check)
}

pub fn check_updates() -> crate::updater::UpdateStateDto {
    let (channel, auto_check) = update_settings_from_service();
    let dto = match transact(RequestKind::CheckUpdate) {
        Ok(ResponseKind::UpToDate | ResponseKind::Available { .. }) => {
            crate::updater::check_updates_with_base(channel, auto_check, None, None)
        }
        Ok(ResponseKind::Locked) => {
            let mut state = crate::updater::set_channel_state(channel, auto_check);
            state.status = "error".to_string();
            state.error = Some("unlock before checking for updates".to_string());
            state
        }
        _ => {
            let mut state = crate::updater::set_channel_state(channel, auto_check);
            state.status = "error".to_string();
            state.error = Some("service is unavailable".to_string());
            state
        }
    };
    if let Some(app) = APP.get() {
        let _ = app.emit("update-state", dto.clone());
    }
    dto
}

/// Runs periodic background update checks when `auto_check` is enabled.
/// Makes zero outbound network connections when `auto_check` is off.
fn watch_auto_updates() {
    let mut initial = true;
    while !QUIT.load(Ordering::Acquire) {
        let wait_secs = if initial { 5 } else { 6 * 60 * 60 };
        initial = false;
        for _ in 0..wait_secs {
            if QUIT.load(Ordering::Acquire) {
                return;
            }
            thread::sleep(Duration::from_secs(1));
        }
        if QUIT.load(Ordering::Acquire) || current_view().locked() {
            continue;
        }
        let (_channel, auto_check) = update_settings_from_service();
        if auto_check {
            let _ = check_updates();
        }
    }
}

pub fn install_update(confirm_downgrade: bool) -> crate::updater::UpdateStateDto {
    crate::updater::download_and_install(confirm_downgrade, transact)
}

pub fn get_settings() -> Result<softlock_core::UserConfig, String> {
    if let Ok(ResponseKind::Config { toml, .. }) = transact(RequestKind::GetConfig)
        && let Ok(parsed) = softlock_core::Config::parse(&toml)
    {
        return Ok(parsed.parsed().clone());
    }
    Err("Settings unavailable".into())
}

static CONFIG_WRITE_LOCK: Mutex<()> = Mutex::new(());

pub fn save_settings(
    next: softlock_core::UserConfig,
) -> Result<softlock_core::UserConfig, Vec<String>> {
    if current_view().locked() {
        return Err(vec!["Settings cannot be changed while locked".to_string()]);
    }
    let verified = save_settings_and_register_with(
        next,
        transact,
        confirm_sensitive_change,
        replace_registered_hotkey,
    )?;
    *CONFIG_ERRORS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = String::new();
    refresh_hotkey();
    publish_current();
    Ok(verified)
}

#[cfg(test)]
fn save_settings_with<F, C>(
    next: softlock_core::UserConfig,
    tx: F,
    confirm: C,
) -> Result<(softlock_core::UserConfig, actions::Hotkey, String, String), Vec<String>>
where
    F: FnMut(RequestKind) -> Result<ResponseKind, String>,
    C: FnMut() -> bool,
{
    let verified = save_settings_and_register_with(next, tx, confirm, |_, _| {
        HotkeyRegistrationOutcome::NewRegistered
    })?;
    let toml = verified.to_toml_document().unwrap_or_default();
    let hotkey = actions::hotkey_from_document(&toml).unwrap_or_else(actions::default_hotkey);
    Ok((verified, hotkey, String::new(), toml))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotkeyRegistrationOutcome {
    NewRegistered,
    NoOwnerWindow,
    PreviousRestored,
    NeitherRegistered,
    Unknown,
}

impl HotkeyRegistrationOutcome {
    fn to_lresult(self) -> isize {
        match self {
            Self::Unknown | Self::NoOwnerWindow => 0,
            Self::NewRegistered => 1,
            Self::PreviousRestored => 2,
            Self::NeitherRegistered => 3,
        }
    }

    fn from_lresult(raw: isize) -> Self {
        match raw {
            1 => Self::NewRegistered,
            2 => Self::PreviousRestored,
            3 => Self::NeitherRegistered,
            _ => Self::Unknown,
        }
    }
}

fn save_settings_and_register_with<F, C, R>(
    next: softlock_core::UserConfig,
    tx: F,
    confirm: C,
    register: R,
) -> Result<softlock_core::UserConfig, Vec<String>>
where
    F: FnMut(RequestKind) -> Result<ResponseKind, String>,
    C: FnMut() -> bool,
    R: FnMut(&actions::Hotkey, &actions::Hotkey) -> HotkeyRegistrationOutcome,
{
    let toml = next.to_toml_document()?;
    apply_document_and_register_with(toml, true, tx, confirm, register)
}

fn apply_document_and_register_with<F, C, R>(
    document: String,
    preserve_authoritative_updates: bool,
    mut tx: F,
    mut confirm: C,
    mut register: R,
) -> Result<softlock_core::UserConfig, Vec<String>>
where
    F: FnMut(RequestKind) -> Result<ResponseKind, String>,
    C: FnMut() -> bool,
    R: FnMut(&actions::Hotkey, &actions::Hotkey) -> HotkeyRegistrationOutcome,
{
    let _write_guard = CONFIG_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let Ok(ResponseKind::Config {
        toml: previous_toml,
        revision,
    }) = tx(RequestKind::GetConfig)
    else {
        return Err(vec!["Service not running".to_string()]);
    };
    let Ok(previous_parsed) = softlock_core::Config::parse(&previous_toml) else {
        return Err(vec!["Could not read current settings".to_string()]);
    };
    let (toml, expected_parsed) = if preserve_authoritative_updates {
        // D-13: Ordinary full-settings saves must retain authoritative update preferences
        // from the same fresh document whose revision is being written.
        let Ok(mut parsed) = softlock_core::Config::parse(&document) else {
            return Err(vec!["Invalid settings document".to_string()]);
        };
        let mut next = parsed.parsed().clone();
        next.updates = previous_parsed.parsed().updates.clone();
        let merged = next.to_toml_document()?;
        parsed = softlock_core::Config::parse(&merged)
            .map_err(|_| vec!["Invalid settings document".to_string()])?;
        (merged, Some(parsed.parsed().clone()))
    } else {
        let parsed = softlock_core::Config::parse(&document)
            .ok()
            .map(|c| c.parsed().clone());
        (document, parsed)
    };
    let previous_hotkey =
        actions::hotkey_from_document(&previous_toml).unwrap_or_else(actions::default_hotkey);
    let new_hotkey = actions::hotkey_from_document(&toml).unwrap_or_else(actions::default_hotkey);
    let put = match tx(RequestKind::PutConfig {
        toml: toml.clone(),
        base_revision: revision,
    }) {
        Ok(ResponseKind::NeedsConfirmation { .. }) if confirm() => tx(RequestKind::PutConfig {
            toml: toml.clone(),
            base_revision: revision,
        }),
        other => other,
    };
    match put {
        Ok(ResponseKind::Applied) => {
            let applied_revision = revision.saturating_add(1);
            // D-54: Register the new hotkey while holding CONFIG_WRITE_LOCK and compensate ONLY
            // against the exact applied_revision so an independent newer edit is never overwritten.
            let reg = register(&previous_hotkey, &new_hotkey);
            if !matches!(
                reg,
                HotkeyRegistrationOutcome::NewRegistered | HotkeyRegistrationOutcome::NoOwnerWindow
            ) {
                let rollback_msg = match tx(RequestKind::PutConfig {
                    toml: previous_toml.clone(),
                    base_revision: applied_revision,
                }) {
                    Ok(ResponseKind::Applied) => {
                        let restored_rev = applied_revision.saturating_add(1);
                        let verified_rollback = matches!(
                            tx(RequestKind::GetConfig),
                            Ok(ResponseKind::Config {
                                toml: ref after_toml,
                                revision: after_rev,
                            }) if after_rev == restored_rev && after_toml == &previous_toml
                        );
                        if !verified_rollback {
                            "Could not register that hotkey and could not verify restored settings; reload to reconcile"
                        } else {
                            match reg {
                                HotkeyRegistrationOutcome::PreviousRestored => {
                                    "Could not register that hotkey; kept the previous hotkey"
                                }
                                HotkeyRegistrationOutcome::NeitherRegistered => {
                                    "Could not register that hotkey and the previous hotkey could not be restored; previous settings were restored"
                                }
                                HotkeyRegistrationOutcome::Unknown => {
                                    "Hotkey registration status is unknown; previous settings were restored"
                                }
                                HotkeyRegistrationOutcome::NewRegistered
                                | HotkeyRegistrationOutcome::NoOwnerWindow => unreachable!(),
                            }
                        }
                    }
                    Ok(ResponseKind::Conflict) => {
                        "Could not register that hotkey and settings changed concurrently; reload to reconcile"
                    }
                    _ => {
                        "Could not register that hotkey and could not restore the previous settings; reload to reconcile"
                    }
                };
                *CONFIG_ERRORS
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner()) = rollback_msg.to_string();
                return Err(vec![rollback_msg.to_string()]);
            }
            // D-50: Verify effective authority state, revision progression, and intended fields
            // via fresh readback before reporting synchronized success.
            let Ok(ResponseKind::Config {
                toml: effective_toml,
                revision: after_revision,
            }) = tx(RequestKind::GetConfig)
            else {
                return Err(vec![
                    "Settings saved, but could not verify effective settings; reload to confirm"
                        .to_string(),
                ]);
            };
            let Ok(effective) = softlock_core::Config::parse(&effective_toml) else {
                return Err(vec![
                    "Settings saved, but could not verify effective settings; reload to confirm"
                        .to_string(),
                ]);
            };
            if after_revision != applied_revision
                || expected_parsed
                    .as_ref()
                    .is_some_and(|exp| effective.parsed() != exp)
            {
                return Err(vec![
                    "Settings changed concurrently after save; reload to verify".to_string(),
                ]);
            }
            sync_takeover_from_toml(&effective_toml);
            Ok(effective.parsed().clone())
        }
        Ok(ResponseKind::Invalid { errors }) => Err(errors),
        Ok(ResponseKind::NeedsConfirmation { fields }) => Err(vec![format!(
            "Confirmation needed for: {}",
            fields.join(", ")
        )]),
        Ok(ResponseKind::Locked) => {
            Err(vec!["Settings cannot be changed while locked".to_string()])
        }
        Ok(ResponseKind::Conflict) => Err(vec![
            "Settings changed elsewhere; reload and try again".to_string(),
        ]),
        _ => Err(vec!["Could not save settings".to_string()]),
    }
}

pub fn open_preview(look: softlock_core::LockScreenLook) -> Result<(), String> {
    if current_view().locked() {
        return Err("Unlock before opening a preview".to_string());
    }
    let exe = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join("softlock-lockhost.exe")))
        .filter(|path| path.is_file())
        .ok_or_else(|| "Lock host executable not found".to_string())?;

    let mut command = std::process::Command::new(exe);
    command.arg("--preview");
    match look.display {
        softlock_core::DisplayMode::Opaque => {
            command.args(["--display", "opaque"]);
        }
        softlock_core::DisplayMode::Dimmed { percent } => {
            command.args(["--display", "dimmed", "--dim-percent"]);
            command.arg(percent.clamp(10, 90).to_string());
        }
        softlock_core::DisplayMode::Transparent => {
            command.args(["--display", "transparent"]);
        }
    }
    command.args([
        "--show-clock",
        if look.show_clock { "true" } else { "false" },
        "--clock-24h",
        if look.clock_24h { "true" } else { "false" },
        "--show-date",
        if look.show_date { "true" } else { "false" },
        "--show-unlock-hint",
        if look.show_unlock_hint {
            "true"
        } else {
            "false"
        },
        "--bg-color",
        &look.background_color,
        "--text-color",
        &look.text_color,
        "--text-opacity",
        &look.text_opacity.clamp(30, 100).to_string(),
    ]);
    if let Some(message) = look.message
        && !message.is_empty()
    {
        command.args(["--message", &message]);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not launch preview: {error}"))
}

pub fn set_update_settings(
    channel: Option<softlock_core::UpdateChannel>,
    auto_check: Option<bool>,
) -> crate::updater::UpdateStateDto {
    if current_view().locked() {
        let mut dto = crate::updater::current_state();
        dto.status = "error".to_string();
        dto.error = Some("Settings cannot be changed while locked".to_string());
        return dto;
    }
    match set_update_settings_with_confirm(channel, auto_check, transact, confirm_sensitive_change)
    {
        Ok(verified) => {
            crate::updater::set_channel_state(verified.updates.channel, verified.updates.auto_check)
        }
        Err(reason) => {
            let mut dto = crate::updater::current_state();
            dto.status = "error".to_string();
            dto.error = Some(reason);
            dto
        }
    }
}

#[cfg(test)]
fn set_update_settings_with<F>(
    channel: Option<softlock_core::UpdateChannel>,
    auto_check: Option<bool>,
    tx: F,
) -> Result<softlock_core::UserConfig, String>
where
    F: FnMut(RequestKind) -> Result<ResponseKind, String>,
{
    set_update_settings_with_confirm(channel, auto_check, tx, || false)
}

fn set_update_settings_with_confirm<F, C>(
    channel: Option<softlock_core::UpdateChannel>,
    auto_check: Option<bool>,
    mut tx: F,
    mut confirm: C,
) -> Result<softlock_core::UserConfig, String>
where
    F: FnMut(RequestKind) -> Result<ResponseKind, String>,
    C: FnMut() -> bool,
{
    let _write_guard = CONFIG_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let Ok(ResponseKind::Config { toml, revision }) = tx(RequestKind::GetConfig) else {
        return Err("Service not running".to_string());
    };
    let updated = crate::updater::rewrite_updates_toml(&toml, channel, auto_check);
    let response = match tx(RequestKind::PutConfig {
        toml: updated.clone(),
        base_revision: revision,
    }) {
        Ok(ResponseKind::NeedsConfirmation { .. }) if confirm() => tx(RequestKind::PutConfig {
            toml: updated,
            base_revision: revision,
        }),
        other => other,
    };
    match response {
        Ok(ResponseKind::Applied) => {
            let Ok(ResponseKind::Config {
                toml: effective_toml,
                revision: after_revision,
            }) = tx(RequestKind::GetConfig)
            else {
                return Err("Could not verify updated preferences".to_string());
            };
            let effective = softlock_core::Config::parse(&effective_toml)
                .map_err(|_| "Could not parse verified preferences".to_string())?;
            let parsed = effective.parsed();
            let channel_ok = channel.is_none_or(|ch| parsed.updates.channel == ch);
            let auto_ok = auto_check.is_none_or(|ac| parsed.updates.auto_check == ac);
            if after_revision != revision.saturating_add(1) || !channel_ok || !auto_ok {
                return Err("Update preferences changed concurrently; reload to verify".to_string());
            }
            Ok(parsed.clone())
        }
        Ok(ResponseKind::Conflict) => Err("Conflict".to_string()),
        Ok(ResponseKind::Locked) => Err("Locked".to_string()),
        Ok(ResponseKind::NeedsConfirmation { .. }) => {
            Err("Confirmation required to save update preferences".to_string())
        }
        Ok(ResponseKind::Invalid { errors }) if !errors.is_empty() => Err(errors.join("; ")),
        _ => Err("Could not save update preferences".to_string()),
    }
}

fn enqueue_lock(source: LockSource) {
    enqueue(TrayAction::Lock(source));
}

fn enqueue_hard_lock() {
    enqueue(TrayAction::HardLock);
}

fn enqueue(action: TrayAction) {
    if let Some(sender) = LOCK_WAKE.get() {
        let _ = sender.send(action);
    } else {
        run_tray_action(action);
    }
}

fn start_lock_worker() {
    let (sender, receiver) = mpsc::channel::<TrayAction>();
    let _ = LOCK_WAKE.set(sender);
    thread::spawn(move || {
        while let Ok(action) = receiver.recv() {
            if QUIT.load(Ordering::Acquire) {
                break;
            }
            run_tray_action(action);
        }
    });
}

fn run_tray_action(action: TrayAction) {
    match action {
        TrayAction::Lock(source) => perform_lock(source),
        TrayAction::HardLock => perform_hard_lock(),
    }
}

fn perform_hard_lock() {
    perform_and_refresh(actions::hard_lock_request());
}

pub fn lock_for_real() {
    enqueue_hard_lock();
}

pub fn list_running_apps() -> Vec<softlock_core::RunningAppCandidate> {
    match transact(RequestKind::ListRunningApps) {
        Ok(ResponseKind::RunningApps { apps }) => apps,
        _ => Vec::new(),
    }
}

fn perform_lock(source: LockSource) {
    if matches!(source, LockSource::App | LockSource::Tray) && current_view().locked() {
        return;
    }
    perform_and_refresh(actions::lock_request(source));
}

fn perform_and_refresh(request: RequestKind) {
    let started = current_view().seq;
    // The acknowledgement is never evidence of the resulting state.
    let next = if transact(request).is_ok() {
        read_status()
    } else {
        OwnerView::unknown()
    };
    publish_if_current(next, Some(started));
}

pub enum PinSend {
    Stored,
    NeedsConfirmation,
    Failed,
}

pub fn confirm_sensitive_change() -> bool {
    matches!(
        transact(RequestKind::ConfirmSensitiveChange {
            token: Secret::new(b""),
        }),
        Ok(ResponseKind::Ok)
    )
}

pub fn send_pin(pin: Secret) -> PinSend {
    let retry_pin = Secret::new(pin.expose());
    match transact(RequestKind::SetPin { pin }) {
        Ok(ResponseKind::Ok) => PinSend::Stored,
        Ok(ResponseKind::NeedsConfirmation { .. }) => {
            if confirm_sensitive_change() {
                match transact(RequestKind::SetPin { pin: retry_pin }) {
                    Ok(ResponseKind::Ok) => PinSend::Stored,
                    Ok(ResponseKind::NeedsConfirmation { .. }) => PinSend::NeedsConfirmation,
                    _ => PinSend::Failed,
                }
            } else {
                PinSend::NeedsConfirmation
            }
        }
        _ => PinSend::Failed,
    }
}

pub fn current_notice() -> String {
    notice_text()
}

fn publish_current() {
    commit_view(None, None);
}

static CURSOR_REFRESH_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn focus_existing_instance(show_window: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let class_name = wide(&owner_class_name());
    let Ok(existing) = (unsafe { FindWindowW(PCWSTR(class_name.as_ptr()), PCWSTR::null()) }) else {
        return false;
    };
    if existing.0.is_null() {
        return false;
    }
    if show_window {
        let _ = unsafe { PostMessageW(Some(existing), WM_SHOW_MAIN, WPARAM(0), LPARAM(0)) };
    }
    true
}

fn show_main_window() {
    #[cfg(not(test))]
    {
        use tauri::Manager;
        if let Some(app) = APP.get()
            && let Some(window) = app.get_webview_window("main")
        {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

fn input_desktop_is_default() -> bool {
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS, GetUserObjectInformationW,
        OpenInputDesktop, UOI_NAME,
    };

    let Ok(desk) = (unsafe {
        OpenInputDesktop(
            DESKTOP_CONTROL_FLAGS(0),
            false,
            DESKTOP_ACCESS_FLAGS(0x0001),
        )
    }) else {
        return false;
    };
    let mut buf = [0u16; 64];
    let mut needed: u32 = 0;
    let ok = unsafe {
        GetUserObjectInformationW(
            windows::Win32::Foundation::HANDLE(desk.0),
            UOI_NAME,
            Some(buf.as_mut_ptr().cast::<core::ffi::c_void>()),
            (buf.len() * 2) as u32,
            Some(&mut needed),
        )
    }
    .is_ok();
    unsafe {
        let _ = CloseDesktop(desk);
    }
    if !ok {
        return false;
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let name = String::from_utf16_lossy(&buf[..nul]);
    name.eq_ignore_ascii_case("Default")
}

fn wait_for_default_desktop(timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if input_desktop_is_default() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    input_desktop_is_default()
}

fn switch_desktop_cursor_refresh() -> bool {
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, OpenDesktopW, SwitchDesktop,
    };

    // On Windows 11 after a WTSDisconnectSession console reconnect, DWM can
    // leave the hardware mouse cursor plane unbound until a desktop switch
    // (like Ctrl+Alt+Del -> Esc) occurs. Switching to a temporary desktop and
    // immediately back to Default (~15ms) triggers the exact same Win32k/DWM
    // cursor rebind without touching SPI_SETCURSORS, mouse trails, or PT_PEN.
    const DESKTOP_SWITCHDESKTOP: u32 = 0x0100;
    const DESKTOP_ALL_ACCESS: u32 = 0x000F_01FF;
    let default_name = wide("Default");
    let temp_name = wide("sl_cursor_refresh");
    unsafe {
        let Ok(default_desk) = OpenDesktopW(
            PCWSTR(default_name.as_ptr()),
            DESKTOP_CONTROL_FLAGS(0),
            false,
            DESKTOP_SWITCHDESKTOP,
        ) else {
            return false;
        };
        let Ok(temp_desk) = CreateDesktopW(
            PCWSTR(temp_name.as_ptr()),
            PCWSTR::null(),
            None,
            DESKTOP_CONTROL_FLAGS(0),
            DESKTOP_ALL_ACCESS,
            None,
        ) else {
            let _ = CloseDesktop(default_desk);
            return false;
        };
        let switched = SwitchDesktop(temp_desk).is_ok();
        if switched {
            std::thread::sleep(Duration::from_millis(20));
            let _ = SwitchDesktop(default_desk);
        }
        let _ = CloseDesktop(temp_desk);
        let _ = CloseDesktop(default_desk);
        switched
    }
}

fn send_mouse_arrow_nudge() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
    };
    let step_right = [INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 4,
                dy: 0,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }];
    let step_left = [INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: -4,
                dy: 0,
                mouseData: 0,
                dwFlags: MOUSEEVENTF_MOVE,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }];
    unsafe {
        let _ = SendInput(&step_right, std::mem::size_of::<INPUT>() as i32);
    }
    std::thread::sleep(Duration::from_millis(30));
    unsafe {
        let _ = SendInput(&step_left, std::mem::size_of::<INPUT>() as i32);
    }
}

fn unvanish_cursor_on_desktop(after_os_lock: bool) {
    // Never touch SPI_SETMOUSETRAILS, SPI_SETCURSORSHADOW, SPI_SETCURSORS, or
    // PT_PEN so user cursor themes, sizes, shadows, and pointer mode stay intact.
    if after_os_lock {
        let _ = switch_desktop_cursor_refresh();
        std::thread::sleep(Duration::from_millis(40));
    }
    send_mouse_arrow_nudge();
}

fn schedule_cursor_refresh(after_os_lock: bool) {
    if CURSOR_REFRESH_ACTIVE.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        if after_os_lock {
            // Wait until Windows actually switches back from Winlogon to the
            // Default desktop, then pause briefly for DWM reconnect to finish.
            if wait_for_default_desktop(Duration::from_secs(5)) {
                std::thread::sleep(Duration::from_millis(450));
                unvanish_cursor_on_desktop(true);
            }
        } else {
            std::thread::sleep(Duration::from_millis(150));
            unvanish_cursor_on_desktop(false);
        }
        CURSOR_REFRESH_ACTIVE.store(false, Ordering::Release);
    });
}

fn publish(view: &OwnerView) {
    publish_if_current(view.clone(), None);
}

fn publish_if_current(next: OwnerView, expected: Option<u64>) {
    commit_view(Some(next), expected);
}

fn replace_view(slot: &mut OwnerView, next: Option<OwnerView>, expected: Option<u64>) -> bool {
    if expected.is_some_and(|seq| seq != slot.seq) {
        return false;
    }
    let seq = slot.seq + 1;
    if let Some(next) = next {
        *slot = next;
    } else if slot.seq == 0 {
        // A UI-only refresh cannot turn initial checking into a failed check.
        return true;
    }
    slot.seq = seq;
    true
}

fn commit_view(next: Option<OwnerView>, expected: Option<u64>) {
    let (prev_state, snapshot) = {
        let mut slot = view_slot()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let prev = slot.state;
        if QUIT.load(Ordering::Acquire) || !replace_view(&mut slot, next, expected) {
            return;
        }
        (prev, slot.clone())
    };
    let view = &snapshot;
    if prev_state.is_some()
        && prev_state != Some(softlock_core::StateName::Unlocked)
        && view.state == Some(softlock_core::StateName::Unlocked)
    {
        // Refresh the DWM cursor plane after unlock / Winlogon -> Default return.
        let after_os_lock = matches!(
            prev_state,
            Some(softlock_core::StateName::OsLocked | softlock_core::StateName::FailingClosed)
        );
        schedule_cursor_refresh(after_os_lock);
    }
    write_status(view);
    let raw = WINDOW.load(Ordering::Acquire);
    if raw != 0 {
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        let _ = unsafe { PostMessageW(Some(hwnd), WM_REFRESH, WPARAM(0), LPARAM(0)) };
    }
    if let Some(app) = APP.get() {
        let _ = app.emit("owner-view", crate::view_dto(view));
    }
}

pub fn set_fallback_notice(notice: String) {
    *FALLBACK_NOTICE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = notice;
}

fn registered_hotkey() -> actions::Hotkey {
    current_config()
        .and_then(|document| actions::hotkey_from_document(&document))
        .unwrap_or_else(actions::default_hotkey)
}

fn current_hotkey_label() -> Option<String> {
    current_config().map(|document| actions::hotkey_label(&document))
}

fn current_config() -> Option<String> {
    match transact(RequestKind::GetConfig) {
        Ok(ResponseKind::Config { toml, .. }) => {
            sync_takeover_from_toml(&toml);
            Some(toml)
        }
        _ => None,
    }
}

fn refresh_hotkey() {
    let label = current_config()
        .map(|document| actions::hotkey_label(&document))
        .unwrap_or_else(|| actions::hotkey_label(""));
    *CONFIG_HOTKEY
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = label;
}

struct HotkeySwap<'a> {
    previous: &'a actions::Hotkey,
    next: &'a actions::Hotkey,
}

fn replace_registered_hotkey(
    previous: &actions::Hotkey,
    next: &actions::Hotkey,
) -> HotkeyRegistrationOutcome {
    let raw = WINDOW.load(Ordering::Acquire);
    if raw == 0 {
        HOTKEY_STATE.store(HOTKEY_UNKNOWN, Ordering::Release);
        return HotkeyRegistrationOutcome::NoOwnerWindow;
    }
    let hwnd = HWND(raw as *mut core::ffi::c_void);
    if !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(hwnd)).as_bool() } {
        WINDOW.store(0, Ordering::Release);
        HOTKEY_STATE.store(HOTKEY_UNKNOWN, Ordering::Release);
        return HotkeyRegistrationOutcome::Unknown;
    }
    if same_hotkey(previous, next) && HOTKEY_STATE.load(Ordering::Acquire) == HOTKEY_REGISTERED {
        return HotkeyRegistrationOutcome::NewRegistered;
    }
    let owner_tid = unsafe { GetWindowThreadProcessId(hwnd, None) };
    let current_tid = unsafe { GetCurrentThreadId() };
    if owner_tid == 0 {
        WINDOW.store(0, Ordering::Release);
        HOTKEY_STATE.store(HOTKEY_UNKNOWN, Ordering::Release);
        return HotkeyRegistrationOutcome::Unknown;
    }
    if owner_tid == current_tid {
        return replace_registered_hotkey_on_window_thread(hwnd, previous, next);
    }
    let swap = HotkeySwap { previous, next };
    let ptr = (&raw const swap) as isize;
    let res = unsafe { SendMessageW(hwnd, WM_REPLACE_HOTKEY, Some(WPARAM(0)), Some(LPARAM(ptr))) };
    HotkeyRegistrationOutcome::from_lresult(res.0)
}

fn replace_registered_hotkey_on_window_thread(
    hwnd: HWND,
    previous: &actions::Hotkey,
    next: &actions::Hotkey,
) -> HotkeyRegistrationOutcome {
    // D-59: Keep WTS session notification registration alive for the full owner window lifetime;
    // only unregister the hotkey itself during a chord swap.
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), 1);
    }
    if register_hotkey(hwnd, next) {
        HOTKEY_STATE.store(HOTKEY_REGISTERED, Ordering::Release);
        return HotkeyRegistrationOutcome::NewRegistered;
    }
    *CONFIG_ERRORS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) =
        "the new hotkey could not be registered".to_string();
    if register_hotkey(hwnd, previous) {
        HOTKEY_STATE.store(HOTKEY_REGISTERED, Ordering::Release);
        HotkeyRegistrationOutcome::PreviousRestored
    } else {
        HOTKEY_STATE.store(HOTKEY_FAILED, Ordering::Release);
        HotkeyRegistrationOutcome::NeitherRegistered
    }
}

fn register_hotkey(hwnd: HWND, hotkey: &actions::Hotkey) -> bool {
    let ok = unsafe {
        RegisterHotKey(
            Some(hwnd),
            1,
            hotkey_modifiers(hotkey),
            u32::from(hotkey.virtual_key),
        )
        .is_ok()
    };
    let err = if ok { 0 } else { unsafe { GetLastError().0 } };
    HOTKEY_ERROR.store(err, Ordering::Release);
    ok
}

fn hotkey_status_label(state: u8) -> &'static str {
    match state {
        HOTKEY_REGISTERED => "ok",
        HOTKEY_FAILED => "failed",
        _ => "unknown",
    }
}

fn hotkey_modifiers(hotkey: &actions::Hotkey) -> HOT_KEY_MODIFIERS {
    let mut modifiers = HOT_KEY_MODIFIERS(0);
    if hotkey.control {
        modifiers |= MOD_CONTROL;
    }
    if hotkey.alt {
        modifiers |= MOD_ALT;
    }
    if hotkey.shift {
        modifiers |= MOD_SHIFT;
    }
    modifiers
}

fn same_hotkey(left: &actions::Hotkey, right: &actions::Hotkey) -> bool {
    left.control == right.control
        && left.alt == right.alt
        && left.shift == right.shift
        && left.virtual_key == right.virtual_key
}

#[cfg(any(test, feature = "simulated-physical", feature = "live-fail-closed"))]
pub fn poll_config_once() {
    static SEEN: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
    let mut seen = SEEN.lock().unwrap_or_else(|poison| poison.into_inner());
    let path = profile_config_path()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    if seen.0 != path {
        seen.0 = path;
        seen.1.clear();
    }
    observe_config(&mut seen.1);
}

fn read_status() -> OwnerView {
    match transact(RequestKind::GetStatus) {
        Ok(response @ (ResponseKind::Status { .. } | ResponseKind::Busy)) => {
            view_from_status(&response)
        }
        _ => OwnerView::unknown(),
    }
}

pub fn refresh_from_service() -> bool {
    let started = current_view().seq;
    let next = read_status();
    let received = next.state.is_some();
    publish_if_current(next, Some(started));
    received
}

fn watch_config_file() {
    let mut seen = String::new();
    while !QUIT.load(Ordering::Acquire) {
        thread::sleep(Duration::from_millis(400));
        observe_config(&mut seen);
    }
}

fn config_watch_ready(view: &OwnerView) -> bool {
    view.service_running && view.state.is_some()
}

fn observe_config(seen: &mut String) {
    if !config_watch_ready(&current_view()) {
        return;
    }
    let Some(path) = profile_config_path() else {
        return;
    };
    let Some(disk) = read_user_file(&path) else {
        return;
    };
    if disk != *seen {
        let locked = current_view().locked();
        // A failed read of the effective config must not swallow the edit.
        // The next poll tries the same bytes again.
        let Some(effective) = current_config() else {
            return;
        };
        let action = actions::config_disk_action(locked, &effective, &disk);
        *seen = disk.clone();
        match action {
            actions::ConfigDisk::Save => {
                match apply_document_and_register_with(
                    disk,
                    false,
                    transact,
                    || false,
                    replace_registered_hotkey,
                ) {
                    Ok(_) => {
                        *CONFIG_ERRORS
                            .lock()
                            .unwrap_or_else(|poison| poison.into_inner()) = String::new();
                        refresh_hotkey();
                        publish_current();
                    }
                    Err(errors) => {
                        *CONFIG_ERRORS
                            .lock()
                            .unwrap_or_else(|poison| poison.into_inner()) = errors.join("\n");
                        refresh_hotkey();
                        publish_current();
                    }
                }
            }
            actions::ConfigDisk::Offer => {
                CONFIG_OFFER.store(true, Ordering::Release);
                *PENDING_CONFIG
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner()) = disk;
                publish_current();
            }
            actions::ConfigDisk::Unchanged => {}
        }
    }
    let errors_path = path.with_file_name(softlock_core::CONFIG_ERRORS_NAME);
    if let Some(errors) = read_user_file(&errors_path) {
        let mut slot = CONFIG_ERRORS
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if *slot != errors {
            *slot = errors;
            drop(slot);
            publish_current();
        }
    }
}

fn profile_config_path() -> Option<std::path::PathBuf> {
    #[cfg(any(feature = "simulated-physical", feature = "live-fail-closed"))]
    if let Ok(dir) = std::env::var("SOFTLOCK_CONFIG_DIR")
        && !dir.is_empty()
        && config_override_allowed()
    {
        return Some(std::path::PathBuf::from(dir).join(softlock_core::CONFIG_FILE_NAME));
    }
    roaming_config()
}

#[cfg(feature = "simulated-physical")]
fn config_override_allowed() -> bool {
    true
}

#[cfg(all(feature = "live-fail-closed", not(feature = "simulated-physical")))]
fn config_override_allowed() -> bool {
    softlock_windows::runner_may_lock().is_ok()
}

fn roaming_config() -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
    };
    let wide =
        unsafe { SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG(0), None) }
            .ok()?;
    let text = unsafe { wide.to_string() }.ok()?;
    unsafe { CoTaskMemFree(Some(wide.0.cast())) };
    Some(
        std::path::PathBuf::from(text)
            .join(softlock_core::SERVICE_NAME)
            .join(softlock_core::CONFIG_FILE_NAME),
    )
}

fn read_user_file(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let file = open_user_file(path, false)?;
    let read = call_with_deadline(Duration::from_secs(5), move || {
        let mut limited = file.take(MAX_CONFIG_BYTES as u64 + 1);
        let mut body = String::new();
        limited.read_to_string(&mut body).ok()?;
        if body.len() > MAX_CONFIG_BYTES {
            return None;
        }
        Some(body)
    });
    read.flatten()
}

fn write_user_file(path: &std::path::Path, body: &str) -> bool {
    use std::io::Write;
    if body.len() > MAX_CONFIG_BYTES {
        return false;
    }
    let Some(mut file) = open_user_file(path, true) else {
        return false;
    };
    let body = body.to_string();
    call_with_deadline(Duration::from_secs(5), move || {
        file.write_all(body.as_bytes()).is_ok() && file.set_len(body.len() as u64).is_ok()
    })
    .unwrap_or(false)
}

/// `None` when `work` is still running. The worker is left blocked; the
/// caller has to fail closed instead of waiting with it.
fn call_with_deadline<T: Send + 'static>(
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(work());
    });
    receiver.recv_timeout(limit).ok()
}

#[cfg(test)]
#[derive(Clone, Copy, Default)]
struct WalkTestOverrides {
    open_limit_ms: u64,
    walk_pause_ms: u64,
}

#[cfg(test)]
std::thread_local! {
    static WALK_TEST_OVERRIDES: std::cell::Cell<WalkTestOverrides> =
        const { std::cell::Cell::new(WalkTestOverrides { open_limit_ms: 0, walk_pause_ms: 0 }) };
}

#[cfg(test)]
struct WalkTestGuard {
    previous: WalkTestOverrides,
}

#[cfg(test)]
impl WalkTestGuard {
    fn new(open_limit_ms: u64, walk_pause_ms: u64) -> Self {
        let previous = WALK_TEST_OVERRIDES.with(|cell| {
            cell.replace(WalkTestOverrides {
                open_limit_ms,
                walk_pause_ms,
            })
        });
        Self { previous }
    }
}

#[cfg(test)]
impl Drop for WalkTestGuard {
    fn drop(&mut self) {
        WALK_TEST_OVERRIDES.with(|cell| cell.set(self.previous));
    }
}

fn open_limit() -> Duration {
    #[cfg(test)]
    {
        let millis = WALK_TEST_OVERRIDES.with(|cell| cell.get().open_limit_ms);
        if millis != 0 {
            return Duration::from_millis(millis);
        }
    }
    Duration::from_secs(5)
}

fn open_user_file(path: &std::path::Path, write: bool) -> Option<File> {
    let path_buf = path.to_path_buf();
    #[cfg(test)]
    let pause_ms = WALK_TEST_OVERRIDES.with(|cell| cell.get().walk_pause_ms);
    // A walk that does not return, or that refuses the path, does not fall
    // back to a full-path open. That open would follow a junction in a parent.
    call_with_deadline(open_limit(), move || {
        #[cfg(test)]
        if pause_ms != 0 {
            thread::sleep(Duration::from_millis(pause_ms));
        }
        open_user_file_walk(&path_buf, write)
    })
    .flatten()
}

fn open_user_file_walk(path: &std::path::Path, write: bool) -> Option<File> {
    use windows::Win32::Storage::FileSystem::{FILE_GENERIC_READ, FILE_GENERIC_WRITE};
    let text = path.to_string_lossy().replace('/', "\\");
    if text.contains("..") {
        return None;
    }
    let mut names = text.split('\\').filter(|part| !part.is_empty());
    let drive = names.next()?;
    let bytes = drive.as_bytes();
    if bytes.len() != 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    let names: Vec<&str> = names.collect();
    if names.is_empty() {
        return None;
    }
    let file_access = if write {
        FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0
    } else {
        FILE_GENERIC_READ.0
    };
    // Each component is opened from the parent handle, with the reparse
    // option, so a junction swapped in between checks is not followed.
    let mut current = open_root(drive)?;
    if handle_is_reparse(current) {
        close_user_handle(current);
        return None;
    }
    for (index, name) in names.iter().enumerate() {
        let last = index + 1 == names.len();
        let access = if last { file_access } else { DIR_OPEN };
        let child = match open_relative(Some(current), name, access, !last) {
            Some(child) => child,
            None => {
                close_user_handle(current);
                return None;
            }
        };
        close_user_handle(current);
        if handle_is_reparse(child) {
            close_user_handle(child);
            return None;
        }
        if last {
            return Some(unsafe { File::from_raw_handle(child.0) });
        }
        current = child;
    }
    close_user_handle(current);
    None
}

const DIR_OPEN: u32 = 0x0001 | 0x0020 | 0x0080 | 0x0010_0000;

fn close_user_handle(handle: windows::Win32::Foundation::HANDLE) {
    unsafe {
        let _ = CloseHandle(handle);
    }
}

fn open_relative(
    parent: Option<windows::Win32::Foundation::HANDLE>,
    name: &str,
    access: u32,
    directory: bool,
) -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    if name.is_empty() || name.contains('\\') || name.contains('/') || name.contains("..") {
        return None;
    }
    let mut wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut unicode = UserUnicodeString {
        length: ((wide.len() - 1) * 2) as u16,
        maximum_length: (wide.len() * 2) as u16,
        buffer: wide.as_mut_ptr(),
    };
    let mut attributes = UserObjectAttributes {
        length: std::mem::size_of::<UserObjectAttributes>() as u32,
        root_directory: parent
            .map(|handle| handle.0)
            .unwrap_or(std::ptr::null_mut()),
        object_name: &mut unicode,
        attributes: 0x0000_0040,
        security_descriptor: std::ptr::null_mut(),
        security_quality_of_service: std::ptr::null_mut(),
    };
    let mut iosb = UserIoStatus {
        status: 0,
        information: 0,
    };
    let mut raw = std::ptr::null_mut();
    let mut options = if directory {
        0x0000_0001 | 0x0000_0020
    } else {
        0x0000_0040 | 0x0000_0020
    };
    options |= 0x0020_0000;
    let status = unsafe {
        NtCreateFile(
            &mut raw,
            access,
            &mut attributes,
            &mut iosb,
            std::ptr::null_mut(),
            FILE_ATTRIBUTE_NORMAL.0,
            0x0000_0007,
            1,
            options,
            std::ptr::null_mut(),
            0,
        )
    };
    if status < 0 || raw.is_null() {
        None
    } else {
        Some(HANDLE(raw))
    }
}

#[repr(C)]
struct UserUnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

#[repr(C)]
struct UserObjectAttributes {
    length: u32,
    root_directory: *mut core::ffi::c_void,
    object_name: *mut UserUnicodeString,
    attributes: u32,
    security_descriptor: *mut core::ffi::c_void,
    security_quality_of_service: *mut core::ffi::c_void,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<UserObjectAttributes>() == 48);

#[repr(C)]
struct UserIoStatus {
    status: isize,
    information: usize,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtCreateFile(
        file_handle: *mut *mut core::ffi::c_void,
        desired_access: u32,
        object_attributes: *mut UserObjectAttributes,
        io_status_block: *mut UserIoStatus,
        allocation_size: *mut i64,
        file_attributes: u32,
        share_access: u32,
        create_disposition: u32,
        create_options: u32,
        ea_buffer: *mut core::ffi::c_void,
        ea_length: u32,
    ) -> i32;
}

fn open_root(drive: &str) -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::core::PCWSTR;
    // `NtCreateFile` on `\??\C:\` plus `FileAttributeTagInfo` fails for the
    // volume root, and a failed query was treated as a reparse. Every config
    // read then stopped. `CreateFileW` is the same root open the service uses.
    let path = wide(&format!("{drive}\\"));
    unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            DIR_OPEN,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
        .ok()
    }
}

fn handle_is_reparse(handle: windows::Win32::Foundation::HANDLE) -> bool {
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(handle, &mut info) }.is_err() {
        return true;
    }
    info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
}

fn notice_text() -> String {
    let mut parts = Vec::new();
    let fallback = FALLBACK_NOTICE
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    if !fallback.is_empty() {
        parts.push(fallback);
    }
    if HOTKEY_STATE.load(Ordering::Acquire) == HOTKEY_FAILED {
        parts.push(ui_text("hotkeyUnavailable"));
    }
    if let Some(notice) = actions::autostart_failure_notice(AUTOSTART_CODE.load(Ordering::Acquire))
    {
        parts.push(notice);
    }
    parts.join("; ")
}

fn write_status(view: &OwnerView) {
    let Some(path) = status_file_path() else {
        return;
    };
    let seq = STATUS_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    let hotkey = hotkey_status_label(HOTKEY_STATE.load(Ordering::Acquire));
    let hotkey_err = HOTKEY_ERROR.load(Ordering::Acquire);
    let label = HOTKEY_LABEL
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let mut text = status_text(view);
    text.push_str(&format!("hotkey={hotkey}\n"));
    text.push_str(&format!("hotkey_err={hotkey_err}\n"));
    text.push_str(&format!("chord={label}\n"));
    text.push_str(&format!("notice={}\n", notice_text()));
    text.push_str(&format!("seq={seq}\n"));
    text.push_str(&format!("hwnd={}\n", WINDOW.load(Ordering::Acquire)));
    write_status_atomic(&path, &text, seq);
}

fn write_status_atomic(path: &str, text: &str, seq: u64) {
    use windows::Win32::Storage::FileSystem::{MOVEFILE_REPLACE_EXISTING, MoveFileExW};

    static STATUS_WRITE_LOCK: Mutex<()> = Mutex::new(());
    let _guard = STATUS_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let tmp = format!("{path}.{seq}.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let src = wide(&tmp);
        let dst = wide(path);
        let moved = unsafe {
            MoveFileExW(
                PCWSTR(src.as_ptr()),
                PCWSTR(dst.as_ptr()),
                MOVEFILE_REPLACE_EXISTING,
            )
            .is_ok()
        };
        if moved {
            return;
        }
        let _ = std::fs::remove_file(&tmp);
    }
    let _ = std::fs::write(path, text);
}

fn cancel_watch_read() {
    let tid = WATCH_THREAD.load(Ordering::Acquire);
    if tid == 0 {
        return;
    }
    let Ok(thread) = (unsafe { OpenThread(THREAD_TERMINATE, false, tid) }) else {
        return;
    };
    unsafe {
        let _ = CancelSynchronousIo(thread);
        let _ = CloseHandle(thread);
    }
}

enum StatusFlight {
    Idle,
    Reading,
    Queued(u64),
}

impl StatusFlight {
    // One worker owns the read. A burst replaces its single queued follow-up.
    fn request(&mut self, seq: u64) -> bool {
        if matches!(self, Self::Idle) {
            *self = Self::Reading;
            true
        } else {
            *self = Self::Queued(seq);
            false
        }
    }

    fn finish(&mut self) -> Option<u64> {
        if let Self::Queued(seq) = *self {
            *self = Self::Reading;
            Some(seq)
        } else {
            *self = Self::Idle;
            None
        }
    }
}

// Keep the subscription reader responsive during a blocking metadata request.
fn request_status() {
    static FLIGHT: Mutex<StatusFlight> = Mutex::new(StatusFlight::Idle);
    let flight = || FLIGHT.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut started = {
        let mut pending = flight();
        let seq = current_view().seq;
        if QUIT.load(Ordering::Acquire) || !pending.request(seq) {
            return;
        }
        seq
    };
    thread::spawn(move || {
        while !QUIT.load(Ordering::Acquire) {
            let next = read_status();
            publish_if_current(next, Some(started));
            let Some(seq) = flight().finish() else {
                return;
            };
            started = seq;
        }
    });
}

fn watch_states() {
    WATCH_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::Release);
    while !QUIT.load(Ordering::Acquire) {
        let mut io = match connect_retry() {
            Ok(io) => io,
            Err(_) => {
                publish(&OwnerView::unknown());
                thread::sleep(Duration::from_millis(300));
                continue;
            }
        };
        let id = client::next_id();
        match exchange(&mut io, id, &RequestKind::Subscribe) {
            Ok(ResponseKind::Accepted) => {}
            Ok(ResponseKind::Busy) => {
                publish(&OwnerView::busy());
                thread::sleep(Duration::from_millis(300));
                continue;
            }
            _ => {
                publish(&OwnerView::unknown());
                thread::sleep(Duration::from_millis(300));
                continue;
            }
        }
        loop {
            if QUIT.load(Ordering::Acquire) {
                return;
            }
            let frame = match client::read_one(&mut io) {
                Ok(frame) => frame,
                Err(_) => {
                    publish(&OwnerView::unknown());
                    break;
                }
            };
            let decoded = client::decode_response(&frame);
            if let Ok(ResponseKind::FellBackToOsLock { fallback }) = &decoded {
                set_fallback_notice(actions::fallback_notice(fallback));
            }
            match decoded {
                Ok(ResponseKind::StateChanged { .. } | ResponseKind::Status { .. }) => {
                    let next = client::view_after(&current_view(), &decoded);
                    publish(&next);
                    if next.service_version.is_none() {
                        request_status();
                    }
                }
                Ok(ResponseKind::FellBackToOsLock { .. }) => publish_current(),
                Ok(ResponseKind::Busy) => {
                    publish(&OwnerView::busy());
                    break;
                }
                _ => {
                    publish(&OwnerView::unknown());
                    break;
                }
            }
        }
    }
}

fn window_loop() -> i32 {
    let class_name = wide(&owner_class_name());
    let instance = match unsafe { GetModuleHandleW(None) } {
        Ok(instance) => instance,
        Err(_) => return 1,
    };
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        return 1;
    }
    let hwnd = match unsafe {
        CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            Default::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    } {
        Ok(hwnd) => hwnd,
        Err(_) => return 1,
    };
    WINDOW.store(hwnd.0 as isize, Ordering::Release);
    publish_owner_hwnd(hwnd);
    let hotkey = registered_hotkey();
    let registered = register_hotkey(hwnd, &hotkey);
    let label = current_hotkey_label().unwrap_or_else(|| "Ctrl+Alt+Shift+L".to_string());
    *HOTKEY_LABEL
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = label;
    HOTKEY_STATE.store(
        if registered {
            HOTKEY_REGISTERED
        } else {
            HOTKEY_FAILED
        },
        Ordering::Release,
    );
    add_tray(hwnd);
    unsafe {
        let _ = windows::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(
            hwnd,
            windows::Win32::System::RemoteDesktop::NOTIFY_FOR_THIS_SESSION,
        );
        let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(
            Some(hwnd),
            TIMER_IDLE_CHECK,
            IDLE_CHECK_INTERVAL_MS,
            None,
        );
    }
    let lid_notify = unsafe {
        windows::Win32::System::Power::RegisterPowerSettingNotification(
            windows::Win32::Foundation::HANDLE(hwnd.0),
            &GUID_LIDSWITCH_STATE_CHANGE,
            windows::Win32::UI::WindowsAndMessaging::REGISTER_NOTIFICATION_FLAGS(0),
        )
        .ok()
    };
    publish_current();
    let mut message = MSG::default();
    loop {
        let pulled = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if pulled.0 == 0 || pulled.0 == -1 {
            break;
        }
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    unsafe {
        if let Some(handle) = lid_notify {
            let _ = windows::Win32::System::Power::UnregisterPowerSettingNotification(handle);
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(hwnd), TIMER_IDLE_CHECK);
        let _ = windows::Win32::System::RemoteDesktop::WTSUnRegisterSessionNotification(hwnd);
        let _ = UnregisterHotKey(Some(hwnd), 1);
    }
    remove_tray(hwnd);
    WINDOW.store(0, Ordering::Release);
    HOTKEY_STATE.store(HOTKEY_UNKNOWN, Ordering::Release);
    0
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_HOTKEY => {
            enqueue_lock(LockSource::Hotkey);
            LRESULT(0)
        }
        WM_LOCK_APP => {
            lock_from_app();
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_TRAY => {
            let event = (lparam.0 as u32) & 0xffff;
            if event == WM_LBUTTONUP {
                show_main_window();
            } else if event == WM_RBUTTONUP {
                show_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_SHOW_MAIN => {
            show_main_window();
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_WTSSESSION_CHANGE => {
            const WTS_CONSOLE_DISCONNECT: usize = 0x2;
            const WTS_REMOTE_DISCONNECT: usize = 0x4;
            const WTS_SESSION_LOCK: usize = 0x7;
            const WTS_SESSION_UNLOCK: usize = 0x8;
            match wparam.0 {
                WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT | WTS_SESSION_LOCK => {
                    OS_SESSION_LOCKED.store(true, Ordering::Release);
                }
                WTS_SESSION_UNLOCK => {
                    OS_SESSION_LOCKED.store(false, Ordering::Release);
                    let now_ms =
                        unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
                    LAST_AUTO_LOCK_MS.store(now_ms, Ordering::Release);
                }
                _ => {}
            }
            publish(&OwnerView::unknown());
            request_status();
            if wparam.0 == WTS_SESSION_UNLOCK {
                schedule_cursor_refresh(true);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xffff {
                CMD_OPEN => show_main_window(),
                CMD_LOCK => enqueue_lock(LockSource::Tray),
                CMD_HARD_LOCK => enqueue_hard_lock(),
                CMD_QUIT => {
                    let _ = request_quit();
                }
                _ => {}
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_TIMER => {
            if wparam.0 == TIMER_IDLE_CHECK {
                maybe_trigger_idle_lock();
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_POWERBROADCAST => {
            const PBT_POWERSETTINGCHANGE: usize = 0x8013;
            if wparam.0 == PBT_POWERSETTINGCHANGE && lparam.0 != 0 {
                let setting = unsafe {
                    &*(lparam.0 as *const windows::Win32::System::Power::POWERBROADCAST_SETTING)
                };
                if setting.PowerSetting == GUID_LIDSWITCH_STATE_CHANGE
                    && setting.DataLength >= 1
                    && setting.Data[0] == 0
                {
                    maybe_trigger_lid_lock();
                }
            }
            LRESULT(1)
        }
        WM_REFRESH => {
            update_tray(hwnd);
            LRESULT(0)
        }
        WM_REPLACE_HOTKEY => {
            if lparam.0 == 0 {
                return LRESULT(0);
            }
            let swap = unsafe { &*(lparam.0 as *const HotkeySwap<'_>) };
            let outcome =
                replace_registered_hotkey_on_window_thread(hwnd, swap.previous, swap.next);
            LRESULT(outcome.to_lresult())
        }
        WM_DESTROY => {
            remove_tray(hwnd);
            WINDOW.store(0, Ordering::Release);
            HOTKEY_STATE.store(HOTKEY_UNKNOWN, Ordering::Release);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn show_menu(hwnd: HWND) {
    let menu = match unsafe { CreatePopupMenu() } {
        Ok(menu) => menu,
        Err(_) => return,
    };
    let view = current_view();
    let status = wide(&view.status_line());
    let service = wide(view.service_line());
    let lock_now = wide(&ui_text("lockNow"));
    let lock_for_real = wide(&ui_text("lockForReal"));
    let quit = wide(&ui_text("quit"));
    let notice = wide(&notice_text());
    unsafe {
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 1, PCWSTR(status.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 2, PCWSTR(service.as_ptr()));
        if !notice_text().is_empty() {
            let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 3, PCWSTR(notice.as_ptr()));
        }
        let open_label = wide(&format!("Open {}", softlock_core::PRODUCT_DISPLAY_NAME));
        let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, PCWSTR(open_label.as_ptr()));
        let lock_flags = if view.locked() {
            MF_STRING | MF_GRAYED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, lock_flags, CMD_LOCK, PCWSTR(lock_now.as_ptr()));
        let _ = AppendMenuW(
            menu,
            if view.service_running {
                MF_STRING
            } else {
                MF_STRING | MF_GRAYED
            },
            CMD_HARD_LOCK,
            PCWSTR(lock_for_real.as_ptr()),
        );
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, PCWSTR(quit.as_ptr()));
        let mut point = windows::Win32::Foundation::POINT::default();
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, point.x, point.y, Some(0), hwnd, None);
        let _ = DestroyMenu(menu);
    }
}

fn publish_owner_hwnd(hwnd: HWND) {
    #[cfg(feature = "live-fail-closed")]
    {
        if softlock_windows::runner_may_lock().is_ok()
            && let Ok(path) = std::env::var("SOFTLOCK_OWNER_HWND")
        {
            let _ = std::fs::write(path, (hwnd.0 as isize).to_string());
        }
    }
    #[cfg(not(feature = "live-fail-closed"))]
    {
        let _ = hwnd;
    }
}

fn add_tray(hwnd: HWND) {
    let data = tray_data(hwnd);
    let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
}

fn update_tray(hwnd: HWND) {
    let data = tray_data(hwnd);
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
}

fn remove_tray(hwnd: HWND) {
    let data = tray_data(hwnd);
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
}

fn load_tray_icon() -> windows::Win32::UI::WindowsAndMessaging::HICON {
    let module = unsafe {
        GetModuleHandleW(None)
            .ok()
            .map(windows::Win32::Foundation::HINSTANCE::from)
    };
    if let Some(hinst) = module
        && let Ok(icon) = unsafe { LoadIconW(Some(hinst), PCWSTR(32512 as *const u16)) }
        && !icon.is_invalid()
    {
        return icon;
    }
    unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() }
}

/// Returns `true` when the Windows session is locked (default OS lock screen),
/// disconnected, or on the secure desktop (Winlogon/UAC) where the user's
/// interactive input desktop is not openable.
fn is_os_lock_screen_active() -> bool {
    if OS_SESSION_LOCKED.load(Ordering::Acquire) {
        return true;
    }
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop,
    };
    match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) } {
        Ok(desktop) => {
            let _ = unsafe { CloseDesktop(desktop) };
            false
        }
        Err(_) => true,
    }
}

fn maybe_trigger_idle_lock() {
    if !TAKEOVER_IDLE_LOCK.load(Ordering::Acquire) || is_os_lock_screen_active() {
        return;
    }
    let view = current_view();
    if !view.service_running || view.state != Some(softlock_core::StateName::Unlocked) {
        return;
    }
    let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    let last_ms = LAST_AUTO_LOCK_MS.load(Ordering::Acquire);
    if now_ms.saturating_sub(last_ms) < AUTO_LOCK_COOLDOWN_MS {
        return;
    }
    let mut info = windows::Win32::UI::Input::KeyboardAndMouse::LASTINPUTINFO {
        cbSize: std::mem::size_of::<windows::Win32::UI::Input::KeyboardAndMouse::LASTINPUTINFO>()
            as u32,
        dwTime: 0,
    };
    if !unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetLastInputInfo(&mut info) }
        .as_bool()
    {
        return;
    }
    let tick32 = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
    let idle_ms = u64::from(tick32.wrapping_sub(info.dwTime));
    let threshold_ms =
        u64::from(TAKEOVER_IDLE_MINUTES.load(Ordering::Acquire).clamp(1, 240)) * 60_000;
    if idle_ms >= threshold_ms {
        LAST_AUTO_LOCK_MS.store(now_ms, Ordering::Release);
        enqueue_lock(LockSource::App);
    }
}

fn maybe_trigger_lid_lock() {
    if !TAKEOVER_LID_CLOSE.load(Ordering::Acquire) || is_os_lock_screen_active() {
        return;
    }
    let view = current_view();
    if !view.service_running || view.state != Some(softlock_core::StateName::Unlocked) {
        return;
    }
    let now_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    let last_ms = LAST_AUTO_LOCK_MS.load(Ordering::Acquire);
    if now_ms.saturating_sub(last_ms) < 5_000 {
        return;
    }
    LAST_AUTO_LOCK_MS.store(now_ms, Ordering::Release);
    enqueue_lock(LockSource::App);
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = load_tray_icon();
    let view = current_view();
    let notice = notice_text();
    let tip = wide(&format!(
        "{} — {}{}",
        view.status_line(),
        view.service_line(),
        if notice.is_empty() {
            String::new()
        } else {
            format!(" — {notice}")
        }
    ));
    for (index, unit) in tip.iter().take(data.szTip.len()).enumerate() {
        data.szTip[index] = *unit;
    }
    data
}

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_APPROVED_RUN_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

const STARTUP_UNAVAILABLE: &str = "Startup setting unavailable";

fn registry_run_value(
    root: windows::Win32::System::Registry::HKEY,
) -> Result<Option<String>, String> {
    use windows::Win32::System::Registry::{
        KEY_READ, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    let subkey = wide(RUN_SUBKEY);
    let name = wide(autostart_value_name());
    let mut hkey = windows::Win32::System::Registry::HKEY::default();
    let opened =
        unsafe { RegOpenKeyExW(root, PCWSTR(subkey.as_ptr()), Some(0), KEY_READ, &mut hkey) };
    if opened == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if opened.is_err() {
        return Err(STARTUP_UNAVAILABLE.into());
    }
    let mut kind = REG_VALUE_TYPE(0);
    let mut bytes_len: u32 = 0;
    let probe = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut bytes_len),
        )
    };
    if probe.is_err() || kind != REG_SZ || !(2..=4096).contains(&bytes_len) {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return if probe == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
            Ok(None)
        } else {
            Err(STARTUP_UNAVAILABLE.into())
        };
    }
    let mut buf = vec![0u16; (bytes_len as usize).div_ceil(2)];
    let read = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr().cast::<u8>()),
            Some(&mut bytes_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if read.is_err() || kind != REG_SZ {
        return Err(STARTUP_UNAVAILABLE.into());
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Ok(Some(String::from_utf16_lossy(&buf[..nul])))
}

fn startup_approved_disabled() -> Result<bool, String> {
    use windows::Win32::System::Registry::{
        KEY_READ, REG_BINARY, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    let subkey = wide(STARTUP_APPROVED_RUN_SUBKEY);
    let name = wide(autostart_value_name());
    let mut hkey = windows::Win32::System::Registry::HKEY::default();
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
    };
    if opened == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    if opened.is_err() {
        return Err(STARTUP_UNAVAILABLE.into());
    }
    let mut kind = REG_VALUE_TYPE(0);
    let mut data = [0u8; 16];
    let mut bytes_len = data.len() as u32;
    let read = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(data.as_mut_ptr()),
            Some(&mut bytes_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if read == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    if read.is_err() || kind != REG_BINARY || bytes_len < 4 {
        return Err(STARTUP_UNAVAILABLE.into());
    }
    Ok((data[0] & 0x01) == 1)
}

fn write_startup_approved(enabled: bool) {
    use windows::Win32::System::Registry::REG_BINARY;
    let subkey = wide(STARTUP_APPROVED_RUN_SUBKEY);
    let name = wide(autostart_value_name());
    let mut bytes = [0u8; 12];
    bytes[0] = if enabled { 0x02 } else { 0x03 };
    let _ = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(name.as_ptr()),
            REG_BINARY.0,
            Some(bytes.as_ptr().cast()),
            bytes.len() as u32,
        )
    };
}

/// If an older HKCU Run value exists without `--tray`, upgrade it in place so
/// sign-in launch stays in the tray instead of opening the main window.
fn ensure_autostart_uses_tray() {
    let Ok(Some(existing)) = registry_run_value(HKEY_CURRENT_USER) else {
        return;
    };
    if existing.contains("--tray") {
        return;
    }
    let _ = set_autostart_enabled(true);
}

pub fn autostart_enabled() -> Result<bool, String> {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let has_hkcu = registry_run_value(HKEY_CURRENT_USER)?.is_some();
    let has_hklm = registry_run_value(HKEY_LOCAL_MACHINE)?.is_some();
    if !has_hkcu && !has_hklm {
        return Ok(false);
    }
    Ok(!startup_approved_disabled()?)
}

pub fn reveal_pin() -> Result<String, String> {
    let confirm = transact(RequestKind::ConfirmSensitiveChange {
        token: Secret::new([]),
    })?;
    match confirm {
        ResponseKind::Ok => {}
        ResponseKind::Unauthorized => {
            return Err("Windows Hello verification was cancelled or failed.".to_string());
        }
        ResponseKind::Locked => {
            return Err("Unlock the computer before viewing the PIN.".to_string());
        }
        _ => {
            return Err("Windows Hello confirmation is unavailable.".to_string());
        }
    }
    match transact(RequestKind::RevealPin)? {
        ResponseKind::RevealedPin { pin } => Ok(pin),
        ResponseKind::Invalid { errors } => Err(errors
            .into_iter()
            .next()
            .unwrap_or_else(|| "No viewable PIN is saved.".to_string())),
        ResponseKind::Locked => Err("Unlock the computer before viewing the PIN.".to_string()),
        ResponseKind::Unauthorized | ResponseKind::NeedsConfirmation { .. } => {
            Err("Windows Hello verification is required to view the PIN.".to_string())
        }
        _ => Err("Could not retrieve the saved PIN.".to_string()),
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<bool, String> {
    use windows::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, KEY_SET_VALUE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    };
    let key = wide(RUN_SUBKEY);
    let name = wide(autostart_value_name());
    let has_hklm = registry_run_value(HKEY_LOCAL_MACHINE)?.is_some();
    if enabled {
        if !has_hklm {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let command = wide(&autostart_command(&exe));
            let code = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    PCWSTR(name.as_ptr()),
                    REG_SZ.0,
                    Some(command.as_ptr().cast()),
                    (command.len() * 2) as u32,
                )
            };
            AUTOSTART_CODE.store(code.0, Ordering::Release);
            if code.0 != 0 {
                return Err(format!("Registry write failed ({})", code.0));
            }
        }
        write_startup_approved(true);
        Ok(true)
    } else {
        let mut hkey = windows::Win32::System::Registry::HKEY::default();
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            )
        }
        .is_ok()
        {
            unsafe {
                let _ = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
                let _ = RegCloseKey(hkey);
            }
        }
        if has_hklm {
            write_startup_approved(false);
        }
        AUTOSTART_CODE.store(0, Ordering::Release);
        Ok(false)
    }
}

fn transact(kind: RequestKind) -> Result<ResponseKind, String> {
    // `connect` and `exchange` sit in `CreateFileW` / `ReadFile`. The retry
    // deadline is only checked once those calls return, so a busy pipe held
    // the caller until the job was killed. The worker may stay blocked after
    // this returns; the caller must not.
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let result = (|| {
            let mut io = connect_retry()?;
            exchange(&mut io, client::next_id(), &kind).map_err(|error| format!("{error:?}"))
        })();
        let _ = sender.send(result);
    });
    receiver
        .recv_timeout(Duration::from_secs(20))
        .unwrap_or_else(|_| Err("timed out waiting for the service".to_string()))
}

fn connect_retry() -> Result<File, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match connect() {
            Ok(file) => return Ok(file),
            Err(error) if Instant::now() >= deadline => return Err(error),
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn connect() -> Result<File, String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(open_pipe());
    });
    receiver
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_else(|_| Err("timed out opening the service pipe".to_string()))
}

fn open_pipe() -> Result<File, String> {
    let name = wide(&public_pipe_name());
    let handle = unsafe {
        CreateFileW(
            PCWSTR(name.as_ptr()),
            FILE_GENERIC_READ.0 | FILE_GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
        .map_err(|error| error.to_string())?
    };
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod owner_file_tests {
    #[test]
    fn reconnect_during_status_read_coalesces_to_latest_session() {
        let mut flight = super::StatusFlight::Idle;
        let mut slot = OwnerView::unknown();
        let first = slot.seq;
        assert!(flight.request(first));
        for _ in 0..20 {
            assert!(super::replace_view(
                &mut slot,
                Some(OwnerView::unknown()),
                None
            ));
            assert!(!flight.request(slot.seq));
        }
        let idle = OwnerView {
            service_running: true,
            state: Some(StateName::Unlocked),
            ..OwnerView::unknown()
        };
        assert!(!super::replace_view(
            &mut slot,
            Some(idle.clone()),
            Some(first)
        ));
        assert!(slot.locked());
        let retry = flight.finish().expect("one coalesced refresh");
        assert_eq!(retry, slot.seq);
        assert!(super::replace_view(&mut slot, Some(idle), Some(retry)));
        assert!(!slot.locked());
        assert_eq!(flight.finish(), None);
        assert!(flight.request(slot.seq));
        assert_eq!(flight.finish(), None);
    }

    #[test]
    fn stale_status_cannot_replace_newer_state_or_disconnect() {
        let mut slot = OwnerView::unknown();
        let idle = OwnerView {
            service_running: true,
            state: Some(StateName::Unlocked),
            ..OwnerView::unknown()
        };
        let active = OwnerView {
            state: Some(StateName::Locked),
            ..idle.clone()
        };
        for _ in 0..20 {
            let start = slot.seq;
            assert!(super::replace_view(&mut slot, Some(active.clone()), None));
            assert!(!super::replace_view(
                &mut slot,
                Some(idle.clone()),
                Some(start)
            ));
            assert_eq!(slot.state, Some(StateName::Locked));
            let earlier = slot.seq;
            assert!(super::replace_view(
                &mut slot,
                Some(OwnerView::unknown()),
                None
            ));
            assert!(!super::replace_view(
                &mut slot,
                Some(idle.clone()),
                Some(earlier)
            ));
            assert!(slot.locked());
            assert_eq!(slot.state, None);
            assert_eq!(slot.transport(), "unavailable");
        }
    }

    use super::{
        CONFIG_ERRORS, CONFIG_OFFER, WINDOW, config_errors, config_offer, config_watch_ready,
        poll_config_once, publish, read_user_file, register_hotkey, replace_registered_hotkey,
    };
    use crate::actions::Hotkey;
    use crate::client::OwnerView;
    use softlock_core::{MAX_CONFIG_BYTES, StateName};
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, HWND_MESSAGE, RegisterClassW, WNDCLASSW,
    };
    use windows::core::PCWSTR;

    unsafe extern "system" fn probe_wndproc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn a_walk_that_does_not_return_does_not_open_the_full_path() {
        let dir = temp_dir("sl-nofallback");
        let path = dir.join("config.toml");
        std::fs::write(&path, "secret").expect("write");
        let read = {
            let _guard = super::WalkTestGuard::new(30, 400);
            super::read_user_file(&path)
        };
        assert!(
            read.is_none(),
            "a timed-out component walk opened the file by its full path"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_config_file_is_read() {
        let dir = temp_dir("sl-read");
        let path = dir.join("config.toml");
        std::fs::write(&path, "schema_version = 1\n").expect("write");
        assert_eq!(
            read_user_file(&path).as_deref(),
            Some("schema_version = 1\n")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_oversized_config_file_is_not_read() {
        let dir = temp_dir("sl-over");
        let path = dir.join("config.toml");
        std::fs::write(&path, vec![b'a'; MAX_CONFIG_BYTES + 1]).expect("write");
        assert!(read_user_file(&path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_symlinked_config_file_is_not_read() {
        let dir = temp_dir("sl-owner-link");
        let target = dir.join("target.toml");
        std::fs::write(&target, "secret").expect("target");
        let link = dir.join("config.toml");
        let status = std::process::Command::new("cmd")
            .args([
                "/c",
                "mklink",
                &link.display().to_string(),
                &target.display().to_string(),
            ])
            .status()
            .expect("mklink");
        assert!(status.success(), "mklink did not plant the symlink");
        assert!(read_user_file(&link).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unknown_view_does_not_offer_a_changed_config_file() {
        let dir = temp_dir("sl-offer");
        unsafe {
            std::env::set_var("SOFTLOCK_CONFIG_DIR", &dir);
        }
        std::fs::write(
            dir.join(softlock_core::CONFIG_FILE_NAME),
            "schema_version = 1\n[lock]\nhotkey = \"Ctrl+Alt+Shift+K\"\n",
        )
        .expect("write");
        publish(&OwnerView::unknown());
        CONFIG_OFFER.store(false, Ordering::Release);
        assert!(!config_watch_ready(&OwnerView::unknown()));
        let live = OwnerView {
            seq: 1,
            service_running: true,
            state: Some(StateName::Unlocked),
            lock_source: None,
            service_version: None,
            last_self_check_utc_ms: None,
        };
        assert!(config_watch_ready(&live));
        poll_config_once();
        assert!(!config_offer());
        let _ = std::fs::remove_dir_all(&dir);
    }

    static OWNER_WINDOW_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct GlobalWindowResetGuard;

    impl Drop for GlobalWindowResetGuard {
        fn drop(&mut self) {
            WINDOW.store(0, Ordering::Release);
            super::HOTKEY_STATE.store(super::HOTKEY_UNKNOWN, Ordering::Release);
            *CONFIG_ERRORS
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()) = String::new();
        }
    }

    #[test]
    fn a_failed_hotkey_registration_keeps_the_old_hotkey() {
        let _lock = OWNER_WINDOW_TEST_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let _reset = GlobalWindowResetGuard;
        let class_name = super::wide(&format!("sl-hk-{}", std::process::id()));
        let instance = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None) }
            .expect("module");
        let class = WNDCLASSW {
            lpfnWndProc: Some(probe_wndproc),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        assert!(unsafe { RegisterClassW(&class) } != 0, "class");
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(class_name.as_ptr()),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(instance.into()),
                None,
            )
        }
        .expect("window");
        let blocker = unsafe {
            CreateWindowExW(
                Default::default(),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(class_name.as_ptr()),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(instance.into()),
                None,
            )
        }
        .expect("blocker");
        WINDOW.store(hwnd.0 as isize, Ordering::Release);
        let old = Hotkey {
            control: true,
            alt: true,
            shift: true,
            virtual_key: u16::from(b'8'),
        };
        let new = Hotkey {
            control: true,
            alt: true,
            shift: true,
            virtual_key: u16::from(b'9'),
        };
        assert!(
            register_hotkey(hwnd, &old),
            "the old hotkey did not register"
        );
        assert!(
            unsafe {
                RegisterHotKey(
                    Some(blocker),
                    2,
                    MOD_CONTROL | MOD_ALT | MOD_SHIFT,
                    u32::from(new.virtual_key),
                )
            }
            .is_ok(),
            "the blocker did not take the new hotkey"
        );
        *CONFIG_ERRORS
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = String::new();
        assert_eq!(
            replace_registered_hotkey(&old, &new),
            super::HotkeyRegistrationOutcome::PreviousRestored
        );
        unsafe {
            let _ = UnregisterHotKey(Some(blocker), 2);
        }
        assert!(
            unsafe {
                RegisterHotKey(
                    Some(blocker),
                    2,
                    MOD_CONTROL | MOD_ALT | MOD_SHIFT,
                    u32::from(old.virtual_key),
                )
            }
            .is_err(),
            "the old hotkey was no longer registered"
        );
        assert!(
            config_errors().contains("could not be registered"),
            "{}",
            config_errors()
        );
        unsafe {
            let _ = UnregisterHotKey(Some(hwnd), 1);
            let _ = UnregisterHotKey(Some(blocker), 2);
        }
        WINDOW.store(0, Ordering::Release);
    }

    #[test]
    fn hotkey_state_is_unknown_until_registration_finishes() {
        let _lock = OWNER_WINDOW_TEST_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let _reset = GlobalWindowResetGuard;
        use super::{
            HOTKEY_FAILED, HOTKEY_REGISTERED, HOTKEY_STATE, HOTKEY_UNKNOWN, hotkey_status_label,
            notice_text,
        };
        let previous = HOTKEY_STATE.swap(HOTKEY_UNKNOWN, Ordering::AcqRel);
        assert_eq!(hotkey_status_label(HOTKEY_UNKNOWN), "unknown");
        assert!(
            !notice_text().contains("hotkey unavailable"),
            "unknown hotkey state must not report unavailable"
        );
        HOTKEY_STATE.store(HOTKEY_FAILED, Ordering::Release);
        assert_eq!(hotkey_status_label(HOTKEY_FAILED), "failed");
        assert!(
            notice_text().contains("hotkey unavailable"),
            "failed hotkey state must report unavailable"
        );
        HOTKEY_STATE.store(HOTKEY_REGISTERED, Ordering::Release);
        assert_eq!(hotkey_status_label(HOTKEY_REGISTERED), "ok");
        assert!(
            !notice_text().contains("hotkey unavailable"),
            "registered hotkey state must not report unavailable"
        );
        HOTKEY_STATE.store(previous, Ordering::Release);
    }

    #[test]
    fn replace_registered_hotkey_succeeds_from_another_thread() {
        let _lock = OWNER_WINDOW_TEST_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let _reset = GlobalWindowResetGuard;
        use std::sync::mpsc;
        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyWindow, DispatchMessageW, GetMessageW, MSG, PostMessageW, TranslateMessage,
            WM_CLOSE,
        };

        let (tx, rx) = mpsc::channel::<isize>();
        let old = Hotkey {
            control: true,
            alt: true,
            shift: true,
            virtual_key: b'Q' as u16,
        };
        let new = Hotkey {
            control: true,
            alt: true,
            shift: true,
            virtual_key: b'W' as u16,
        };
        let old_for_win = Hotkey {
            control: old.control,
            alt: old.alt,
            shift: old.shift,
            virtual_key: old.virtual_key,
        };

        let ui = std::thread::spawn(move || {
            let class_name: Vec<u16> = format!("softlock-xthread-{}", std::process::id())
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let class = WNDCLASSW {
                lpfnWndProc: Some(super::wndproc),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            unsafe {
                let _ = RegisterClassW(&class);
            }
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    PCWSTR(class_name.as_ptr()),
                    PCWSTR(class_name.as_ptr()),
                    Default::default(),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    None,
                    None,
                )
            }
            .expect("xthread window");
            assert!(register_hotkey(hwnd, &old_for_win));
            WINDOW.store(hwnd.0 as isize, Ordering::Release);
            let _ = tx.send(hwnd.0 as isize);

            let mut msg = MSG::default();
            loop {
                let got = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                if got.0 == 0 || got.0 == -1 {
                    break;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            unsafe {
                let _ = UnregisterHotKey(Some(hwnd), 1);
                let _ = DestroyWindow(hwnd);
            }
            WINDOW.store(0, Ordering::Release);
        });

        let raw = rx.recv().expect("hwnd from ui thread");
        let replaced = replace_registered_hotkey(&old, &new);
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        let _ = ui.join();
        assert_eq!(
            replaced,
            super::HotkeyRegistrationOutcome::NewRegistered,
            "cross-thread hotkey replacement failed with err={}",
            super::HOTKEY_ERROR.load(Ordering::Acquire)
        );
    }

    #[test]
    fn d13_raw_stale_client_control_demonstrates_unsafe_overwrite() {
        // Control: an uncoordinated stale full document paired with a newer revision overwrites auto_check.
        let mut initial = softlock_core::UserConfig::default();
        initial.updates.auto_check = true;
        let stale_full = initial.to_toml_document().expect("stale doc");

        let pref_updated = crate::updater::rewrite_updates_toml(
            &stale_full,
            Some(softlock_core::UpdateChannel::Dev),
            Some(false),
        );
        let after_pref = softlock_core::Config::parse(&pref_updated).expect("pref parsed");
        assert!(!after_pref.parsed().updates.auto_check);
        assert_eq!(
            after_pref.parsed().updates.channel,
            softlock_core::UpdateChannel::Dev
        );

        // If a raw writer submits stale_full against the new revision without preserving authoritative updates:
        let overwritten = softlock_core::Config::parse(&stale_full).expect("overwritten");
        assert!(overwritten.parsed().updates.auto_check);
        assert_eq!(
            overwritten.parsed().updates.channel,
            softlock_core::UpdateChannel::Stable
        );
    }

    #[test]
    fn d13_save_settings_preserves_authoritative_update_prefs_and_verifies_readback() {
        use super::{RequestKind, ResponseKind};
        use std::sync::{Arc, Mutex as StdMutex};

        struct FakeAuthority {
            toml: String,
            revision: u64,
        }
        let default_toml = softlock_core::UserConfig::default()
            .to_toml_document()
            .expect("default toml");
        let auth = Arc::new(StdMutex::new(FakeAuthority {
            toml: default_toml,
            revision: 1,
        }));
        let tx = {
            let auth = Arc::clone(&auth);
            move |req: RequestKind| -> Result<ResponseKind, String> {
                let mut a = auth.lock().unwrap();
                match req {
                    RequestKind::GetConfig => Ok(ResponseKind::Config {
                        toml: a.toml.clone(),
                        revision: a.revision,
                    }),
                    RequestKind::PutConfig {
                        toml,
                        base_revision,
                    } => {
                        if base_revision != a.revision {
                            return Ok(ResponseKind::Conflict);
                        }
                        a.toml = toml;
                        a.revision += 1;
                        Ok(ResponseKind::Applied)
                    }
                    _ => Err("unexpected".into()),
                }
            }
        };

        // Order A: preference writer commits Dev + auto_check=false first.
        let after_pref = super::set_update_settings_with(
            Some(softlock_core::UpdateChannel::Dev),
            Some(false),
            tx.clone(),
        )
        .expect("pref commit");
        assert!(!after_pref.updates.auto_check);
        assert_eq!(
            after_pref.updates.channel,
            softlock_core::UpdateChannel::Dev
        );

        // Now a stale full-settings caller submits Stable + auto_check=true + show_clock=false.
        let mut stale_full = softlock_core::UserConfig::default();
        stale_full.updates.channel = softlock_core::UpdateChannel::Stable;
        stale_full.updates.auto_check = true;
        stale_full.lock.show_clock = false;

        let (verified, _, _, _) =
            super::save_settings_with(stale_full, tx.clone(), || false).expect("save verified");
        assert!(
            !verified.lock.show_clock,
            "unrelated clock edit must persist"
        );
        assert!(
            !verified.updates.auto_check,
            "authoritative auto_check=false must survive"
        );
        assert_eq!(
            verified.updates.channel,
            softlock_core::UpdateChannel::Dev,
            "authoritative channel=Dev must survive"
        );

        // Verify fresh authority readback agrees completely.
        let final_doc = auth.lock().unwrap().toml.clone();
        let final_cfg = softlock_core::Config::parse(&final_doc).expect("final parse");
        assert!(!final_cfg.parsed().lock.show_clock);
        assert!(!final_cfg.parsed().updates.auto_check);
        assert_eq!(
            final_cfg.parsed().updates.channel,
            softlock_core::UpdateChannel::Dev
        );
    }

    #[test]
    fn d13_conflict_read_failure_and_readback_failure_never_silently_overwrite_or_succeed() {
        use super::{RequestKind, ResponseKind};
        let default_toml = softlock_core::UserConfig::default()
            .to_toml_document()
            .expect("default toml");

        // 1. Read failure: GetConfig fails -> PutConfig must never be called.
        let mut put_called = false;
        let err = super::save_settings_with(
            softlock_core::UserConfig::default(),
            |req| match req {
                RequestKind::GetConfig => Err("pipe closed".into()),
                RequestKind::PutConfig { .. } => {
                    put_called = true;
                    Ok(ResponseKind::Applied)
                }
                _ => Err("unexpected".into()),
            },
            || false,
        )
        .err()
        .expect("read failure must error");
        assert!(!put_called, "must not write defaults on read failure");
        assert!(err[0].contains("Service not running"));

        // 2. Same-revision conflict: PutConfig returns Conflict -> must NOT silently retry.
        let mut put_count = 0usize;
        let err = super::save_settings_with(
            softlock_core::UserConfig::default(),
            |req| match req {
                RequestKind::GetConfig => Ok(ResponseKind::Config {
                    toml: default_toml.clone(),
                    revision: 5,
                }),
                RequestKind::PutConfig { .. } => {
                    put_count += 1;
                    Ok(ResponseKind::Conflict)
                }
                _ => Err("unexpected".into()),
            },
            || false,
        )
        .err()
        .expect("conflict must error");
        assert_eq!(put_count, 1, "must not silently retry over external edit");
        assert!(err[0].contains("Settings changed elsewhere"));

        // 3. Post-write readback failure: PutConfig applies, second GetConfig fails -> uncertainty error.
        let mut get_count = 0usize;
        let err = super::save_settings_with(
            softlock_core::UserConfig::default(),
            |req| match req {
                RequestKind::GetConfig => {
                    get_count += 1;
                    if get_count == 1 {
                        Ok(ResponseKind::Config {
                            toml: default_toml.clone(),
                            revision: 5,
                        })
                    } else {
                        Err("readback timeout".into())
                    }
                }
                RequestKind::PutConfig { .. } => Ok(ResponseKind::Applied),
                _ => Err("unexpected".into()),
            },
            || false,
        )
        .err()
        .expect("failed readback must surface uncertainty");
        assert!(err[0].contains("could not verify effective settings"));
    }

    #[test]
    fn d50_intervening_write_between_applied_and_readback_returns_conflict() {
        use super::{RequestKind, ResponseKind};
        let initial = softlock_core::UserConfig::default();
        let initial_toml = initial.to_toml_document().expect("initial toml");

        // Intervening writer reverts show_clock back to true and bumps revision to 3 before readback.
        let mut requested = initial.clone();
        requested.lock.show_clock = false;
        let mut get_calls = 0usize;
        let err = super::save_settings_with(
            requested,
            |req| match req {
                RequestKind::GetConfig => {
                    get_calls += 1;
                    if get_calls == 1 {
                        Ok(ResponseKind::Config {
                            toml: initial_toml.clone(),
                            revision: 1,
                        })
                    } else {
                        Ok(ResponseKind::Config {
                            toml: initial_toml.clone(),
                            revision: 3,
                        })
                    }
                }
                RequestKind::PutConfig { .. } => Ok(ResponseKind::Applied),
                _ => Err("unexpected".into()),
            },
            || false,
        )
        .err()
        .expect("intervening write must never report synchronized success");
        assert!(err[0].contains("changed concurrently"));

        // Same guard on set_update_settings_with when an intervening writer reverts auto_check.
        let mut pref_gets = 0usize;
        let pref_err = super::set_update_settings_with(
            Some(softlock_core::UpdateChannel::Dev),
            Some(false),
            |req| match req {
                RequestKind::GetConfig => {
                    pref_gets += 1;
                    Ok(ResponseKind::Config {
                        toml: initial_toml.clone(),
                        revision: if pref_gets == 1 { 1 } else { 3 },
                    })
                }
                RequestKind::PutConfig { .. } => Ok(ResponseKind::Applied),
                _ => Err("unexpected".into()),
            },
        )
        .expect_err("intervening preference overwrite must fail");
        assert!(pref_err.contains("changed concurrently"));

        // Confirm retry succeeds when NeedsConfirmation is returned and confirm() approves.
        let mut stored_toml = initial_toml.clone();
        let mut stored_rev = 1u64;
        let mut put_attempts = 0usize;
        let mut confirmed_once = false;
        let ok = super::set_update_settings_with_confirm(
            Some(softlock_core::UpdateChannel::Dev),
            None,
            |req| match req {
                RequestKind::GetConfig => Ok(ResponseKind::Config {
                    toml: stored_toml.clone(),
                    revision: stored_rev,
                }),
                RequestKind::PutConfig { toml, .. } => {
                    put_attempts += 1;
                    if put_attempts == 1 {
                        Ok(ResponseKind::NeedsConfirmation {
                            fields: vec!["takeover".to_string()],
                        })
                    } else {
                        stored_toml = toml;
                        stored_rev += 1;
                        Ok(ResponseKind::Applied)
                    }
                }
                _ => Err("unexpected".into()),
            },
            || {
                confirmed_once = true;
                true
            },
        )
        .expect("confirmed retry must succeed");
        assert!(confirmed_once);
        assert_eq!(put_attempts, 2);
        assert_eq!(ok.updates.channel, softlock_core::UpdateChannel::Dev);

        // Invalid responses surface their actual validation errors.
        let inv_err = super::set_update_settings_with_confirm(
            Some(softlock_core::UpdateChannel::Dev),
            None,
            |req| match req {
                RequestKind::GetConfig => Ok(ResponseKind::Config {
                    toml: initial_toml.clone(),
                    revision: 1,
                }),
                RequestKind::PutConfig { .. } => Ok(ResponseKind::Invalid {
                    errors: vec!["config validation detail".to_string()],
                }),
                _ => Err("unexpected".into()),
            },
            || false,
        )
        .expect_err("invalid response must fail");
        assert_eq!(inv_err, "config validation detail");
    }

    #[test]
    fn d54_hotkey_registration_refusal_compensates_only_at_exact_applied_revision() {
        use super::{HotkeyRegistrationOutcome, RequestKind, ResponseKind};
        let initial = softlock_core::UserConfig::default();
        let initial_toml = initial.to_toml_document().expect("initial toml");
        let mut changed = initial.clone();
        changed.lock.hotkey = "Ctrl+Alt+Shift+K".to_string();
        let changed_toml = changed.to_toml_document().expect("changed toml");

        // 1. Clean compensation with PreviousRestored + verified rollback readback -> may report kept previous hotkey.
        let mut puts = Vec::new();
        let mut gets = 0usize;
        let err = super::save_settings_and_register_with(
            changed.clone(),
            |req| match req {
                RequestKind::GetConfig => {
                    gets += 1;
                    Ok(ResponseKind::Config {
                        toml: initial_toml.clone(),
                        revision: if gets == 1 { 10 } else { 12 },
                    })
                }
                RequestKind::PutConfig {
                    toml,
                    base_revision,
                } => {
                    puts.push((toml, base_revision));
                    Ok(ResponseKind::Applied)
                }
                _ => Err("unexpected".into()),
            },
            || false,
            |_, _| HotkeyRegistrationOutcome::PreviousRestored,
        )
        .expect_err("registration failure must return error");
        assert_eq!(puts.len(), 2);
        assert_eq!(puts[0].1, 10);
        assert_eq!(
            puts[1].1, 11,
            "compensation must target exact applied_revision"
        );
        assert_eq!(puts[1].0, initial_toml);
        assert!(err[0].contains("kept the previous hotkey"));

        // 2. NeitherRegistered -> MUST NEVER claim previous hotkey was kept even if config rollback succeeded.
        let mut nr_gets = 0usize;
        let nr_err = super::save_settings_and_register_with(
            changed.clone(),
            |req| match req {
                RequestKind::GetConfig => {
                    nr_gets += 1;
                    Ok(ResponseKind::Config {
                        toml: initial_toml.clone(),
                        revision: if nr_gets == 1 { 10 } else { 12 },
                    })
                }
                RequestKind::PutConfig { .. } => Ok(ResponseKind::Applied),
                _ => Err("unexpected".into()),
            },
            || false,
            |_, _| HotkeyRegistrationOutcome::NeitherRegistered,
        )
        .expect_err("lost registration must return error");
        assert!(!nr_err[0].contains("kept the previous hotkey"));
        assert!(nr_err[0].contains("previous hotkey could not be restored"));

        // 3. Unknown registration outcome -> MUST NEVER claim previous hotkey was kept.
        let mut unk_gets = 0usize;
        let unk_err = super::save_settings_and_register_with(
            changed.clone(),
            |req| match req {
                RequestKind::GetConfig => {
                    unk_gets += 1;
                    Ok(ResponseKind::Config {
                        toml: initial_toml.clone(),
                        revision: if unk_gets == 1 { 10 } else { 12 },
                    })
                }
                RequestKind::PutConfig { .. } => Ok(ResponseKind::Applied),
                _ => Err("unexpected".into()),
            },
            || false,
            |_, _| HotkeyRegistrationOutcome::Unknown,
        )
        .expect_err("unknown registration must return error");
        assert!(!unk_err[0].contains("kept the previous hotkey"));
        assert!(unk_err[0].contains("registration status is unknown"));

        // 4. Rollback Applied but post-rollback readback diverges -> report reconciliation needed.
        let mut div_gets = 0usize;
        let div_err = super::save_settings_and_register_with(
            changed.clone(),
            |req| match req {
                RequestKind::GetConfig => {
                    div_gets += 1;
                    Ok(ResponseKind::Config {
                        toml: if div_gets == 1 {
                            initial_toml.clone()
                        } else {
                            changed_toml.clone()
                        },
                        revision: if div_gets == 1 { 10 } else { 13 },
                    })
                }
                RequestKind::PutConfig { .. } => Ok(ResponseKind::Applied),
                _ => Err("unexpected".into()),
            },
            || false,
            |_, _| HotkeyRegistrationOutcome::PreviousRestored,
        )
        .expect_err("diverged rollback readback must fail");
        assert!(!div_err[0].contains("kept the previous hotkey"));
        assert!(div_err[0].contains("could not verify restored settings"));

        // 5. Competing writer advanced revision before compensation -> Conflict must NOT retry or overwrite.
        let mut conflict_puts = 0usize;
        let conflict_err = super::save_settings_and_register_with(
            changed.clone(),
            |req| match req {
                RequestKind::GetConfig => Ok(ResponseKind::Config {
                    toml: initial_toml.clone(),
                    revision: 10,
                }),
                RequestKind::PutConfig { .. } => {
                    conflict_puts += 1;
                    if conflict_puts == 1 {
                        Ok(ResponseKind::Applied)
                    } else {
                        Ok(ResponseKind::Conflict)
                    }
                }
                _ => Err("unexpected".into()),
            },
            || false,
            |_, _| HotkeyRegistrationOutcome::PreviousRestored,
        )
        .expect_err("conflicting compensation must report concurrency");
        assert_eq!(conflict_puts, 2, "must not retry compensation on conflict");
        assert!(conflict_err[0].contains("changed concurrently"));

        // 6. Transport failure during compensation -> report unresolved rollback honestly.
        let mut disconnect_puts = 0usize;
        let disc_err = super::save_settings_and_register_with(
            changed,
            |req| match req {
                RequestKind::GetConfig => Ok(ResponseKind::Config {
                    toml: initial_toml.clone(),
                    revision: 10,
                }),
                RequestKind::PutConfig { .. } => {
                    disconnect_puts += 1;
                    if disconnect_puts == 1 {
                        Ok(ResponseKind::Applied)
                    } else {
                        Err("pipe closed".into())
                    }
                }
                _ => Err("unexpected".into()),
            },
            || false,
            |_, _| HotkeyRegistrationOutcome::PreviousRestored,
        )
        .expect_err("failed compensation must report unresolved state");
        assert!(disc_err[0].contains("could not restore the previous settings"));

        // 7. Offer / disk-watcher path uses the same exact-revision bounded compensation (no retry on conflict).
        let mut offer_puts = Vec::new();
        let offer_err = super::apply_document_and_register_with(
            changed_toml,
            false,
            |req| match req {
                RequestKind::GetConfig => Ok(ResponseKind::Config {
                    toml: initial_toml.clone(),
                    revision: 20,
                }),
                RequestKind::PutConfig {
                    toml,
                    base_revision,
                } => {
                    offer_puts.push((toml, base_revision));
                    if offer_puts.len() == 1 {
                        Ok(ResponseKind::Applied)
                    } else {
                        Ok(ResponseKind::Conflict)
                    }
                }
                _ => Err("unexpected".into()),
            },
            || false,
            |_, _| HotkeyRegistrationOutcome::NeitherRegistered,
        )
        .expect_err("offer path conflict must preserve newer revision");
        assert_eq!(offer_puts.len(), 2);
        assert_eq!(offer_puts[0].1, 20);
        assert_eq!(offer_puts[1].1, 21);
        assert!(offer_err[0].contains("changed concurrently"));
    }

    #[test]
    fn d59_hotkey_swap_preserves_session_notification_and_missing_hwnd_returns_unknown() {
        let _lock = OWNER_WINDOW_TEST_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let _reset = GlobalWindowResetGuard;
        let old = super::actions::hotkey_from_document("[lock]\nhotkey = \"Ctrl+Alt+Shift+Q\"")
            .expect("old");
        let new = super::actions::hotkey_from_document("[lock]\nhotkey = \"Ctrl+Alt+Shift+W\"")
            .expect("new");
        let blocked = super::actions::hotkey_from_document("[lock]\nhotkey = \"Ctrl+Alt+Shift+E\"")
            .expect("blocked");

        // 1. Missing owner HWND must NEVER claim NewRegistered or leave HOTKEY_REGISTERED,
        // even for an unchanged chord.
        WINDOW.store(0, Ordering::Release);
        super::HOTKEY_STATE.store(super::HOTKEY_REGISTERED, Ordering::Release);
        assert_eq!(
            replace_registered_hotkey(&old, &old),
            super::HotkeyRegistrationOutcome::NoOwnerWindow
        );
        assert_eq!(
            super::HOTKEY_STATE.load(Ordering::Acquire),
            super::HOTKEY_UNKNOWN
        );
        assert_eq!(
            replace_registered_hotkey(&old, &new),
            super::HotkeyRegistrationOutcome::NoOwnerWindow
        );

        // 1b. Headless accept path (WINDOW == 0 -> NoOwnerWindow) applies and verifies readback
        // without falsely rolling back a valid service config write.
        let initial = softlock_core::UserConfig::default();
        let initial_toml = initial.to_toml_document().expect("initial toml");
        let mut changed = initial.clone();
        changed.lock.hotkey = "Ctrl+Alt+Shift+K".to_string();
        let changed_toml = changed.to_toml_document().expect("changed toml");
        let mut headless_gets = 0usize;
        let accepted = super::apply_document_and_register_with(
            changed_toml.clone(),
            false,
            |req| match req {
                super::RequestKind::GetConfig => {
                    headless_gets += 1;
                    Ok(super::ResponseKind::Config {
                        toml: if headless_gets == 1 {
                            initial_toml.clone()
                        } else {
                            changed_toml.clone()
                        },
                        revision: if headless_gets == 1 { 4 } else { 5 },
                    })
                }
                super::RequestKind::PutConfig { .. } => Ok(super::ResponseKind::Applied),
                _ => Err("unexpected".into()),
            },
            || false,
            replace_registered_hotkey,
        )
        .expect("headless config acceptance must succeed when no owner window exists");
        assert_eq!(accepted.lock.hotkey, "Ctrl+Alt+Shift+K");

        // 2. With a live window subscribed to WTS session notifications, BOTH a successful swap
        // AND a refused swap (target held by another window) must preserve WTS subscription.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                windows::core::w!("STATIC"),
                windows::core::w!("sl-d59-msg"),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
            .expect("message window")
        };
        let blocker = unsafe {
            CreateWindowExW(
                Default::default(),
                windows::core::w!("STATIC"),
                windows::core::w!("sl-d59-blk"),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
            .expect("blocker window")
        };
        let wts_res = unsafe {
            windows::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(
                hwnd,
                windows::Win32::System::RemoteDesktop::NOTIFY_FOR_THIS_SESSION,
            )
        };
        assert!(
            wts_res.is_ok(),
            "WTSRegisterSessionNotification failed on test window: {wts_res:?}"
        );
        WINDOW.store(hwnd.0 as isize, Ordering::Release);
        assert_eq!(
            replace_registered_hotkey(&old, &new),
            super::HotkeyRegistrationOutcome::NewRegistered
        );
        // Block `blocked` chord on another window -> refusal must restore `new` and keep WTS alive.
        let block_ok = unsafe {
            RegisterHotKey(
                Some(blocker),
                2,
                MOD_CONTROL | MOD_ALT | MOD_SHIFT,
                u32::from(blocked.virtual_key),
            )
            .is_ok()
        };
        assert!(block_ok, "blocker could not register chord");
        assert_eq!(
            replace_registered_hotkey(&new, &blocked),
            super::HotkeyRegistrationOutcome::PreviousRestored
        );
        let unreg = unsafe {
            windows::Win32::System::RemoteDesktop::WTSUnRegisterSessionNotification(hwnd)
        };
        assert!(
            unreg.is_ok(),
            "WTS session notification was unexpectedly unregistered during hotkey swap/refusal"
        );
        unsafe {
            let _ = UnregisterHotKey(Some(blocker), 2);
            let _ = UnregisterHotKey(Some(hwnd), 1);
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(blocker);
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
        }

        // 3. Unexpected live owner window loss: stale HWND in WINDOW with HOTKEY_REGISTERED
        // must be detected via IsWindow and return Unknown (never NewRegistered) even on same chord.
        WINDOW.store(hwnd.0 as isize, Ordering::Release);
        super::HOTKEY_STATE.store(super::HOTKEY_REGISTERED, Ordering::Release);
        assert_eq!(
            replace_registered_hotkey(&new, &new),
            super::HotkeyRegistrationOutcome::Unknown
        );
        assert_eq!(
            super::HOTKEY_STATE.load(Ordering::Acquire),
            super::HOTKEY_UNKNOWN
        );
        assert_eq!(WINDOW.load(Ordering::Acquire), 0);
    }
}
