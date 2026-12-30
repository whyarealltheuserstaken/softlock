mod actions;
mod client;
#[cfg(windows)]
mod owner;
mod updater;

#[cfg(all(
    windows,
    any(feature = "simulated-physical", feature = "live-fail-closed")
))]
pub use owner::{
    accept_config as accept_offered_config, config_offer, decline_at,
    decline_config as decline_offered_config, poll_config_once, refresh_from_service,
};

use tauri::Manager;
use zeroize::Zeroize;

use actions::pin_field_error;
use client::OwnerView;
use softlock_core::Secret;

#[derive(Clone, serde::Serialize)]
struct PlatformStatus {
    supported: bool,
    message: Option<String>,
}

#[derive(Clone, serde::Serialize)]
struct OwnerViewDto {
    service_running: bool,
    locked: bool,
    seq: u64,
    transport: &'static str,
    state: Option<String>,
    lock_source: Option<String>,
    status_line: String,
    service_line: String,
    service_version: Option<String>,
    last_self_check_utc_ms: Option<u64>,
    notice: String,
    config_errors: String,
    config_offer: bool,
    config_hotkey: String,
}

#[derive(Clone, serde::Serialize)]
struct SettingsSaveOutcome {
    applied: bool,
    settings: softlock_core::UserConfig,
    errors: Vec<String>,
}

#[derive(Clone, serde::Deserialize)]
struct PreviewRequest {
    display: String,
    dim_percent: u8,
    show_clock: bool,
    #[serde(default = "default_preview_true")]
    clock_24h: bool,
    #[serde(default = "default_preview_true")]
    show_date: bool,
    #[serde(default = "default_preview_true")]
    show_unlock_hint: bool,
    #[serde(default = "default_preview_bg")]
    background_color: String,
    #[serde(default = "default_preview_text")]
    text_color: String,
    #[serde(default = "default_preview_opacity")]
    text_opacity: u8,
    message: String,
}

fn default_preview_true() -> bool {
    true
}

fn default_preview_bg() -> String {
    softlock_core::DEFAULT_LOCK_BG_COLOR.to_string()
}

fn default_preview_text() -> String {
    softlock_core::DEFAULT_LOCK_TEXT_COLOR.to_string()
}

fn default_preview_opacity() -> u8 {
    softlock_core::DEFAULT_LOCK_TEXT_OPACITY
}

#[derive(Clone, serde::Serialize)]
struct PreviewOutcome {
    opened: bool,
    error: Option<String>,
}

#[derive(Clone, serde::Serialize)]
struct PinOutcome {
    accepted: bool,
    field_error: Option<String>,
}

fn current_platform_status() -> PlatformStatus {
    #[cfg(target_os = "linux")]
    {
        let report = softlock_linux::capability_report();
        PlatformStatus {
            supported: report.is_supported(),
            message: Some(report.message.to_string()),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let report = softlock_macos::capability_report();
        PlatformStatus {
            supported: report.is_supported(),
            message: Some(report.message.to_string()),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        PlatformStatus {
            supported: true,
            message: None,
        }
    }
}

fn view_dto(view: &OwnerView) -> OwnerViewDto {
    OwnerViewDto {
        service_running: view.service_running,
        locked: view.locked(),
        seq: view.seq,
        transport: view.transport(),
        state: view.state.map(|state| format!("{state:?}")),
        lock_source: view
            .lock_source
            .map(client::lock_source_name)
            .map(str::to_string),
        status_line: view.status_line(),
        service_line: view.service_line().to_string(),
        service_version: view.service_version.clone(),
        last_self_check_utc_ms: view.last_self_check_utc_ms,
        notice: shown_notice(),
        config_errors: shown_config_errors(),
        config_offer: shown_config_offer(),
        config_hotkey: shown_config_hotkey(),
    }
}

fn shown_config_errors() -> String {
    #[cfg(windows)]
    {
        owner::config_errors()
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

fn shown_config_offer() -> bool {
    #[cfg(windows)]
    {
        owner::config_offer()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn shown_config_hotkey() -> String {
    #[cfg(windows)]
    {
        owner::config_hotkey()
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

fn shown_notice() -> String {
    #[cfg(windows)]
    {
        owner::current_notice()
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

fn shown_view() -> OwnerView {
    #[cfg(windows)]
    {
        owner::current_view()
    }
    #[cfg(not(windows))]
    {
        OwnerView::unknown()
    }
}

#[tauri::command]
fn platform_status() -> PlatformStatus {
    current_platform_status()
}

#[tauri::command]
fn owner_view() -> OwnerViewDto {
    view_dto(&shown_view())
}

#[tauri::command]
async fn refresh_owner_view() -> OwnerViewDto {
    #[cfg(windows)]
    let _ = tauri::async_runtime::spawn_blocking(owner::refresh_from_service).await;
    view_dto(&shown_view())
}

#[tauri::command]
async fn lock_from_app() -> OwnerViewDto {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        owner::lock_from_app();
        view_dto(&shown_view())
    })
    .await
    .unwrap_or_else(|_| view_dto(&shown_view()))
}

#[tauri::command]
async fn lock_for_real() -> OwnerViewDto {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        owner::lock_for_real();
        view_dto(&shown_view())
    })
    .await
    .unwrap_or_else(|_| view_dto(&shown_view()))
}

#[tauri::command]
async fn set_pin(mut pin: String) -> PinOutcome {
    if let Some(code) = pin_field_error(&pin) {
        pin.zeroize();
        return PinOutcome {
            accepted: false,
            field_error: Some(code.to_string()),
        };
    }
    let secret = Secret::new(pin.as_bytes());
    pin.zeroize();
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            pin_outcome(owner::send_pin(secret))
        }
        #[cfg(not(windows))]
        {
            drop(secret);
            PinOutcome {
                accepted: false,
                field_error: None,
            }
        }
    })
    .await
    .unwrap_or(PinOutcome {
        accepted: false,
        field_error: None,
    })
}

#[cfg(windows)]
fn pin_outcome(outcome: owner::PinSend) -> PinOutcome {
    PinOutcome {
        accepted: matches!(outcome, owner::PinSend::Stored),
        field_error: if matches!(outcome, owner::PinSend::NeedsConfirmation) {
            Some("confirmation-needed".to_string())
        } else {
            None
        },
    }
}

#[tauri::command]
fn accept_config() -> OwnerViewDto {
    #[cfg(windows)]
    {
        let _ = owner::accept_config();
    }
    view_dto(&shown_view())
}

#[tauri::command]
fn decline_config() -> OwnerViewDto {
    #[cfg(windows)]
    {
        owner::decline_config();
    }
    view_dto(&shown_view())
}

#[tauri::command]
fn update_state() -> updater::UpdateStateDto {
    #[cfg(windows)]
    {
        owner::update_state()
    }
    #[cfg(not(windows))]
    {
        updater::current_state()
    }
}

#[tauri::command]
async fn check_updates() -> updater::UpdateStateDto {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        {
            owner::check_updates()
        }
        #[cfg(not(windows))]
        {
            let mut state = updater::current_state();
            state.status = "error".to_string();
            state.error = Some("updates run on Windows".to_string());
            state
        }
    })
    .await
    .unwrap_or_else(|_| updater::current_state())
}

#[tauri::command]
async fn install_update(confirm_downgrade: bool) -> updater::UpdateStateDto {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            owner::install_update(confirm_downgrade)
        }
        #[cfg(not(windows))]
        {
            let _ = confirm_downgrade;
            let mut state = updater::current_state();
            state.status = "error".to_string();
            state.error = Some("updates run on Windows".to_string());
            state
        }
    })
    .await
    .unwrap_or_else(|_| updater::current_state())
}

#[tauri::command]
async fn set_update_channel(channel: String) -> updater::UpdateStateDto {
    let invalid_label = channel.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(ch) = updater::parse_channel(&channel) else {
            let mut dto = updater::current_state();
            dto.status = "error".to_string();
            dto.error = Some(format!("Unsupported update channel: {channel}"));
            return dto;
        };
        #[cfg(windows)]
        {
            owner::set_update_settings(Some(ch), None)
        }
        #[cfg(not(windows))]
        {
            let cur = updater::current_state();
            updater::set_channel_state(ch, cur.auto_check)
        }
    })
    .await
    .unwrap_or_else(|_| {
        let mut dto = updater::current_state();
        dto.status = "error".to_string();
        dto.error = Some(format!("Could not save update channel: {invalid_label}"));
        dto
    })
}

#[tauri::command]
async fn set_update_auto_check(auto_check: bool) -> updater::UpdateStateDto {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            owner::set_update_settings(None, Some(auto_check))
        }
        #[cfg(not(windows))]
        {
            let cur = updater::current_state();
            let ch = updater::parse_channel(&cur.channel)
                .unwrap_or(softlock_core::UpdateChannel::Stable);
            updater::set_channel_state(ch, auto_check)
        }
    })
    .await
    .unwrap_or_else(|_| {
        let mut dto = updater::current_state();
        dto.status = "error".to_string();
        dto.error = Some("Could not save automatic update setting".to_string());
        dto
    })
}

#[tauri::command]
async fn get_settings() -> Result<softlock_core::UserConfig, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(owner::get_settings)
            .await
            .map_err(|_| "Settings unavailable".to_string())?
    }
    #[cfg(not(windows))]
    Err("Settings unavailable".into())
}

#[tauri::command]
async fn list_running_apps() -> Vec<softlock_core::RunningAppCandidate> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(owner::list_running_apps)
            .await
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    Vec::new()
}

#[tauri::command]
async fn save_settings(settings: softlock_core::UserConfig) -> SettingsSaveOutcome {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            match owner::save_settings(settings.clone()) {
                Ok(saved) => SettingsSaveOutcome {
                    applied: true,
                    settings: saved,
                    errors: Vec::new(),
                },
                Err(errors) => SettingsSaveOutcome {
                    applied: false,
                    settings,
                    errors,
                },
            }
        }
        #[cfg(not(windows))]
        {
            match settings.to_toml_document() {
                Ok(_) => SettingsSaveOutcome {
                    applied: true,
                    settings,
                    errors: Vec::new(),
                },
                Err(errors) => SettingsSaveOutcome {
                    applied: false,
                    settings: softlock_core::UserConfig::default(),
                    errors,
                },
            }
        }
    })
    .await
    .unwrap_or_else(|_| SettingsSaveOutcome {
        applied: false,
        settings: softlock_core::UserConfig::default(),
        errors: vec!["Failed to save settings".to_string()],
    })
}

#[tauri::command]
fn open_preview(request: PreviewRequest) -> PreviewOutcome {
    let display = match request.display.as_str() {
        "dimmed" => softlock_core::DisplayMode::Dimmed {
            percent: request.dim_percent.clamp(10, 90),
        },
        "transparent" => softlock_core::DisplayMode::Transparent,
        _ => softlock_core::DisplayMode::Opaque,
    };
    let look = softlock_core::LockScreenLook {
        display,
        message: if request.message.is_empty() {
            None
        } else {
            Some(request.message)
        },
        show_clock: request.show_clock,
        clock_24h: request.clock_24h,
        show_date: request.show_date,
        show_unlock_hint: request.show_unlock_hint,
        background_color: request.background_color,
        text_color: request.text_color,
        text_opacity: request.text_opacity.clamp(30, 100),
    };
    #[cfg(windows)]
    {
        match owner::open_preview(look) {
            Ok(()) => PreviewOutcome {
                opened: true,
                error: None,
            },
            Err(error) => PreviewOutcome {
                opened: false,
                error: Some(error),
            },
        }
    }
    #[cfg(not(windows))]
    {
        let _ = look;
        PreviewOutcome {
            opened: false,
            error: Some("Preview runs on Windows".to_string()),
        }
    }
}

#[tauri::command]
fn export_diagnostics() -> Result<String, String> {
    let config_toml = softlock_core::Config::initial().document().to_string();
    let zip = softlock_core::build_diagnostics_zip(env!("CARGO_PKG_VERSION"), &config_toml, "");
    let path = std::env::temp_dir().join("softlock-diagnostics.zip");
    std::fs::write(&path, zip).map_err(|err| err.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
async fn get_autostart() -> Result<bool, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(owner::autostart_enabled)
            .await
            .map_err(|_| "Startup setting unavailable".to_string())?
    }
    #[cfg(not(windows))]
    {
        Err("Startup setting unavailable".into())
    }
}

#[tauri::command]
async fn set_autostart(enabled: bool) -> Result<bool, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(move || owner::set_autostart_enabled(enabled))
            .await
            .map_err(|_| "Failed to update startup setting".to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(enabled)
    }
}

#[tauri::command]
async fn reveal_pin() -> Result<String, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(owner::reveal_pin)
            .await
            .map_err(|_| "Failed to verify Windows Hello".to_string())?
    }
    #[cfg(not(windows))]
    {
        Err("Viewing the saved PIN requires Windows Hello on Windows.".to_string())
    }
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    #[cfg(windows)]
    if owner::request_quit() {
        return;
    }
    app.exit(0);
}

pub fn run() {
    let start_in_tray = std::env::args().any(|arg| arg == "--tray");
    #[cfg(windows)]
    if owner::focus_existing_instance(!start_in_tray) {
        return;
    }
    tauri::Builder::default()
        .setup(move |app| {
            let status = current_platform_status();
            if status.supported && status.message.is_some() {
                eprintln!("error: platform_status reported support together with a message");
            }
            if !status.supported
                && status.message.as_deref() != Some(softlock_core::UNSUPPORTED_PLATFORM_MESSAGE)
            {
                eprintln!("error: platform_status is unsupported without the documented message");
            }
            app.manage(status);
            let window = app
                .get_webview_window("main")
                .expect("the config declares the main window");
            window.set_title(softlock_core::PRODUCT_DISPLAY_NAME)?;
            if start_in_tray {
                let _ = window.hide();
            } else {
                let _ = window.show();
            }
            #[cfg(windows)]
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    owner::run(Some(handle));
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Keep the app running in the system tray so the global lock
                // shortcut and background update checks remain active. Users
                // can exit completely via "Quit" in the tray menu.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            platform_status,
            owner_view,
            refresh_owner_view,
            lock_from_app,
            lock_for_real,
            set_pin,
            accept_config,
            decline_config,
            update_state,
            check_updates,
            install_update,
            set_update_channel,
            set_update_auto_check,
            get_settings,
            list_running_apps,
            save_settings,
            open_preview,
            export_diagnostics,
            get_autostart,
            set_autostart,
            reveal_pin,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}

pub fn run_owner_session() -> i32 {
    #[cfg(windows)]
    {
        owner::run(None)
    }
    #[cfg(not(windows))]
    {
        eprintln!("the owner session runs on Windows");
        1
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stub_backend_is_linked_for_platform_status() {
        let status = super::current_platform_status();
        if cfg!(any(target_os = "linux", target_os = "macos")) {
            assert!(!status.supported);
            assert_eq!(
                status.message.as_deref(),
                Some(softlock_core::UNSUPPORTED_PLATFORM_MESSAGE)
            );
        } else {
            assert!(status.supported);
            assert!(status.message.is_none());
        }
    }
}

#[cfg(test)]
mod projection_tests {
    use super::*;
    use softlock_core::StateName::*;

    #[test]
    fn projection_separates_restriction_from_evidence() {
        let boot = view_dto(&OwnerView::unknown());
        assert_eq!(boot.transport, "connecting");
        assert_eq!(boot.state, None);
        assert!(boot.locked);
        let busy = view_dto(&OwnerView::busy());
        assert_eq!(busy.transport, "busy");
        assert_eq!(busy.status_line, "Protection unknown");
        assert!(busy.locked);
        let name = softlock_core::PRODUCT_DISPLAY_NAME;
        let off = format!("{name} is off");
        let starting = format!("Turning on {name}…");
        for (phase, expected) in [
            (Unlocked, off.as_str()),
            (Arming, starting.as_str()),
            (Locked, "Service reports locked · coverage unverified"),
            (Unlocking, "Unlocking…"),
            (FailingClosed, "Switching to Windows lock…"),
            (OsLocked, "Windows is locked"),
            (Recovering, "Restoring settings…"),
        ] {
            let view = OwnerView {
                service_running: true,
                state: Some(phase),
                seq: 9,
                ..OwnerView::unknown()
            };
            let dto = view_dto(&view);
            assert_eq!(dto.transport, "connected");
            assert_eq!(dto.status_line, expected);
            assert_eq!(dto.seq, 9);
            assert_eq!(dto.locked, phase != Unlocked);
            assert_eq!(dto.state, Some(format!("{phase:?}")));
            assert_eq!(dto.service_version, None);
        }
    }
}
