//! App-side update check and download client.
//!
//! Fetches the static channel manifest and signature, verifies the manifest
//! before displaying "Update available" with release notes, downloads the
//! installer on request, and forwards the bundle to the Service via
//! `InstallUpdate` (where the Service re-verifies every signature itself).
//!
//! When `auto_check` is off, this module makes zero outbound connections.

use std::sync::Mutex;

use serde::Serialize;
use softlock_core::{
    MAX_ARTIFACT_BYTES, MAX_MANIFEST_BYTES, RequestKind, ResponseKind, UpdateChannel,
    UpdateDecision, UpdateManifest, channel_name, channel_public_key, decide_update,
    default_channel_base_url, manifest_urls, verify_manifest,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UpdateStateDto {
    pub channel: String,
    pub auto_check: bool,
    pub status: String,
    pub current_version: String,
    pub available_version: Option<String>,
    pub notes: String,
    pub published_at: Option<String>,
    pub last_checked_utc_ms: Option<u64>,
    pub is_downgrade: bool,
    pub error: Option<String>,
}

impl Default for UpdateStateDto {
    fn default() -> Self {
        Self {
            channel: channel_name(UpdateChannel::Stable).to_string(),
            auto_check: true,
            status: "idle".to_string(),
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            available_version: None,
            notes: String::new(),
            published_at: None,
            last_checked_utc_ms: None,
            is_downgrade: false,
            error: None,
        }
    }
}

fn now_utc_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug)]
struct CachedUpdate {
    channel: UpdateChannel,
    manifest: UpdateManifest,
    manifest_json: String,
    manifest_sig: String,
}

static STATE: Mutex<Option<UpdateStateDto>> = Mutex::new(None);
static CACHED: Mutex<Option<CachedUpdate>> = Mutex::new(None);

pub fn current_state() -> UpdateStateDto {
    STATE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or_default()
}

pub fn set_channel_state(channel: UpdateChannel, auto_check: bool) -> UpdateStateDto {
    let mut guard = STATE.lock().unwrap_or_else(|p| p.into_inner());
    let state = guard.get_or_insert_with(UpdateStateDto::default);
    let next_name = channel_name(channel);
    if state.channel != next_name {
        state.channel = next_name.to_string();
        state.status = "idle".to_string();
        state.available_version = None;
        state.notes.clear();
        state.is_downgrade = false;
        state.error = None;
        *CACHED.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }
    state.auto_check = auto_check;
    state.clone()
}

pub fn parse_channel(name: &str) -> Option<UpdateChannel> {
    match name.trim().to_ascii_lowercase().as_str() {
        "stable" => Some(UpdateChannel::Stable),
        "dev" => Some(UpdateChannel::Dev),
        _ => None,
    }
}

/// Checks the configured channel manifest. Never called automatically when
/// `auto_check` is false.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn check_updates_with_base(
    channel: UpdateChannel,
    auto_check: bool,
    base_url_override: Option<&str>,
    public_key_override: Option<&str>,
) -> UpdateStateDto {
    let current_version = env!("CARGO_PKG_VERSION");
    let base = base_url_override.unwrap_or_else(|| default_channel_base_url(channel));
    let key = public_key_override.unwrap_or_else(|| channel_public_key(channel));
    let (manifest_url, sig_url) = manifest_urls(base, channel);

    let result = (|| -> Result<(UpdateDecision, CachedUpdate), String> {
        let manifest_bytes = fetch_url_bytes(&manifest_url, MAX_MANIFEST_BYTES)?;
        let sig_bytes = fetch_url_bytes(&sig_url, MAX_MANIFEST_BYTES)?;
        let manifest_json = String::from_utf8(manifest_bytes)
            .map_err(|_| "manifest is not valid UTF-8".to_string())?;
        let manifest_sig = String::from_utf8(sig_bytes)
            .map_err(|_| "manifest signature is not valid UTF-8".to_string())?;
        let manifest = verify_manifest(key, channel, manifest_json.as_bytes(), &manifest_sig)
            .map_err(|err| err.message())?;
        let decision =
            decide_update(current_version, &manifest, false).map_err(|err| err.message())?;
        Ok((
            decision,
            CachedUpdate {
                channel,
                manifest,
                manifest_json,
                manifest_sig,
            },
        ))
    })();

    let checked_at = Some(now_utc_ms());
    let next = match result {
        Ok((UpdateDecision::UpToDate, _)) => {
            *CACHED.lock().unwrap_or_else(|p| p.into_inner()) = None;
            UpdateStateDto {
                channel: channel_name(channel).to_string(),
                auto_check,
                status: "up-to-date".to_string(),
                current_version: current_version.to_string(),
                available_version: None,
                notes: String::new(),
                published_at: None,
                last_checked_utc_ms: checked_at,
                is_downgrade: false,
                error: None,
            }
        }
        Ok((UpdateDecision::UpgradeAvailable { version, notes }, cached)) => {
            let published_at = Some(cached.manifest.published_at.clone());
            *CACHED.lock().unwrap_or_else(|p| p.into_inner()) = Some(cached);
            UpdateStateDto {
                channel: channel_name(channel).to_string(),
                auto_check,
                status: "available".to_string(),
                current_version: current_version.to_string(),
                available_version: Some(version),
                notes,
                published_at,
                last_checked_utc_ms: checked_at,
                is_downgrade: false,
                error: None,
            }
        }
        Ok((
            UpdateDecision::DowngradeRequiresConfirmation { version, notes }
            | UpdateDecision::DowngradeConfirmed { version, notes },
            cached,
        )) => {
            let published_at = Some(cached.manifest.published_at.clone());
            *CACHED.lock().unwrap_or_else(|p| p.into_inner()) = Some(cached);
            UpdateStateDto {
                channel: channel_name(channel).to_string(),
                auto_check,
                status: "downgrade".to_string(),
                current_version: current_version.to_string(),
                available_version: Some(version),
                notes,
                published_at,
                last_checked_utc_ms: checked_at,
                is_downgrade: true,
                error: None,
            }
        }
        Err(err) => {
            *CACHED.lock().unwrap_or_else(|p| p.into_inner()) = None;
            UpdateStateDto {
                channel: channel_name(channel).to_string(),
                auto_check,
                status: "error".to_string(),
                current_version: current_version.to_string(),
                available_version: None,
                notes: String::new(),
                published_at: None,
                last_checked_utc_ms: checked_at,
                is_downgrade: false,
                error: Some(err),
            }
        }
    };

    *STATE.lock().unwrap_or_else(|p| p.into_inner()) = Some(next.clone());
    next
}

/// Downloads the cached update artifact and sends `InstallUpdate` via `send`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn download_and_install(
    confirm_downgrade: bool,
    send: impl FnOnce(RequestKind) -> Result<ResponseKind, String>,
) -> UpdateStateDto {
    let cached = CACHED.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let mut state = current_state();
    let Some(cached) = cached else {
        state.status = "error".to_string();
        state.error = Some("no verified update is ready to install".to_string());
        *STATE.lock().unwrap_or_else(|p| p.into_inner()) = Some(state.clone());
        return state;
    };

    let artifact_res = (|| -> Result<(std::path::PathBuf, Option<String>), String> {
        let max_len = usize::try_from(MAX_ARTIFACT_BYTES).unwrap_or(usize::MAX);
        let bytes = fetch_url_bytes(&cached.manifest.artifact_url, max_len)?;
        let sig_url = format!("{}.minisig", cached.manifest.artifact_url);
        let artifact_sig = fetch_url_bytes(&sig_url, MAX_MANIFEST_BYTES)
            .ok()
            .and_then(|b| String::from_utf8(b).ok());
        let dir = std::env::temp_dir().join("softlock-update-download");
        std::fs::create_dir_all(&dir).map_err(|_| "failed to create download folder")?;
        let file = dir.join(format!(
            "installer-{}-{}.msi",
            channel_name(cached.channel),
            cached.manifest.version
        ));
        let part = file.with_extension("msi.part");
        std::fs::write(&part, &bytes).map_err(|_| "failed to write downloaded installer")?;
        std::fs::rename(&part, &file).map_err(|_| "failed to finalize downloaded installer")?;
        Ok((file, artifact_sig))
    })();

    let (artifact_path, artifact_sig) = match artifact_res {
        Ok(pair) => pair,
        Err(err) => {
            state.status = "error".to_string();
            state.error = Some(err);
            *STATE.lock().unwrap_or_else(|p| p.into_inner()) = Some(state.clone());
            return state;
        }
    };

    let req = RequestKind::InstallUpdate {
        version: cached.manifest.version.clone(),
        confirm_downgrade,
        manifest_json: Some(cached.manifest_json),
        manifest_sig: Some(cached.manifest_sig),
        artifact_path: Some(artifact_path.to_string_lossy().into_owned()),
        artifact_sig,
    };

    match send(req) {
        Ok(ResponseKind::Installing) => {
            state.status = "installing".to_string();
            state.error = None;
        }
        Ok(ResponseKind::Locked) => {
            state.status = "error".to_string();
            state.error = Some("unlock before installing an update".to_string());
        }
        Ok(ResponseKind::Invalid { errors }) => {
            state.status = "error".to_string();
            state.error = Some(errors.join("; "));
        }
        Ok(_) => {
            state.status = "error".to_string();
            state.error = Some("unexpected service response".to_string());
        }
        Err(err) => {
            state.status = "error".to_string();
            state.error = Some(err);
        }
    }
    *STATE.lock().unwrap_or_else(|p| p.into_inner()) = Some(state.clone());
    state
}

/// Updates `[updates]` fields (`channel` and/or `auto_check`) in a TOML config
/// string while keeping every other section intact.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn rewrite_updates_toml(
    toml_doc: &str,
    channel: Option<UpdateChannel>,
    auto_check: Option<bool>,
) -> String {
    let mut lines: Vec<String> = toml_doc.lines().map(str::to_string).collect();
    let mut in_updates = false;
    let mut saw_updates_header = false;
    let mut wrote_channel = channel.is_none();
    let mut wrote_auto = auto_check.is_none();
    let mut updates_end = lines.len();

    for (idx, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_updates {
                updates_end = idx;
                in_updates = false;
            }
            if trimmed == "[updates]" {
                in_updates = true;
                saw_updates_header = true;
            }
            continue;
        }
        if !in_updates {
            continue;
        }
        if let Some(ch) = channel
            && trimmed.starts_with("channel")
            && trimmed.contains('=')
        {
            *line = format!("channel = \"{}\"", channel_name(ch));
            wrote_channel = true;
        } else if let Some(auto) = auto_check
            && trimmed.starts_with("auto_check")
            && trimmed.contains('=')
        {
            *line = format!("auto_check = {auto}");
            wrote_auto = true;
        }
    }

    if !saw_updates_header {
        lines.push(String::new());
        lines.push("[updates]".to_string());
        updates_end = lines.len();
    }
    if !wrote_channel && let Some(ch) = channel {
        lines.insert(updates_end, format!("channel = \"{}\"", channel_name(ch)));
        updates_end += 1;
    }
    if !wrote_auto && let Some(auto) = auto_check {
        lines.insert(updates_end, format!("auto_check = {auto}"));
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(windows)]
pub fn fetch_url_bytes(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::{
        URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
        WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
        WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
        WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetOption, WinHttpSetTimeouts,
    };
    use windows::core::{PCWSTR, PWSTR};

    let is_https = url.starts_with("https://");
    let is_loopback_http = url.starts_with("http://127.0.0.1:")
        || url.starts_with("http://localhost:")
        || url.starts_with("http://[::1]:");
    if !is_https && !is_loopback_http {
        return Err("update URL must use HTTPS".to_string());
    }

    struct HandleGuard(*mut c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut parts = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        ..Default::default()
    };
    unsafe {
        WinHttpCrackUrl(&wide_url[..wide_url.len() - 1], 0, &mut parts)
            .map_err(|_| "invalid update URL".to_string())?;
    }
    let host_len = parts.dwHostNameLength as usize;
    let path_len = parts.dwUrlPathLength as usize;
    let mut host_wide = host_buf[..host_len].to_vec();
    host_wide.push(0);
    let mut path_wide = if path_len == 0 {
        vec![b'/' as u16]
    } else {
        path_buf[..path_len].to_vec()
    };
    path_wide.push(0);

    let agent: Vec<u16> = "softlock-updater/1"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let session = unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if session.is_null() {
        return Err("failed to initialize HTTP session".to_string());
    }
    let _session = HandleGuard(session);
    unsafe {
        let _ = WinHttpSetTimeouts(session, 10_000, 15_000, 15_000, 30_000);
        let protocols = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        let _ = WinHttpSetOption(
            Some(session),
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            Some(&protocols.to_ne_bytes()),
        );
    }

    let connect = unsafe { WinHttpConnect(session, PCWSTR(host_wide.as_ptr()), parts.nPort, 0) };
    if connect.is_null() {
        return Err("failed to connect to update host".to_string());
    }
    let _connect = HandleGuard(connect);

    let method: Vec<u16> = "GET".encode_utf16().chain(std::iter::once(0)).collect();
    let flags = if url.starts_with("https://") {
        WINHTTP_FLAG_SECURE
    } else {
        Default::default()
    };
    let request = unsafe {
        WinHttpOpenRequest(
            connect,
            PCWSTR(method.as_ptr()),
            PCWSTR(path_wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        )
    };
    if request.is_null() {
        return Err("failed to open update request".to_string());
    }
    let _request = HandleGuard(request);
    unsafe {
        let redirect_policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        let _ = WinHttpSetOption(
            Some(request),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&redirect_policy.to_ne_bytes()),
        );
    }

    unsafe {
        WinHttpSendRequest(request, None, None, 0, 0, 0)
            .map_err(|_| "update request failed".to_string())?;
        WinHttpReceiveResponse(request, std::ptr::null_mut())
            .map_err(|_| "update response failed".to_string())?;
    }

    let mut status_code: u32 = 0;
    let mut status_len = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast()),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|_| "failed to read HTTP status".to_string())?;
    }
    if status_code != 200 {
        return Err(format!("update server returned HTTP {status_code}"));
    }

    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let mut read = 0u32;
        unsafe {
            WinHttpReadData(
                request,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .map_err(|_| "failed reading update body".to_string())?;
        }
        if read == 0 {
            break;
        }
        if out.len().saturating_add(read as usize) > max_bytes {
            return Err("update payload exceeds size limit".to_string());
        }
        out.extend_from_slice(&buf[..read as usize]);
    }
    Ok(out)
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn fetch_url_bytes(_url: &str, _max_bytes: usize) -> Result<Vec<u8>, String> {
    Err("updates run on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrite_updates_toml_preserves_other_sections_and_parses() {
        let initial = softlock_core::Config::initial().document().to_string();
        let updated = rewrite_updates_toml(&initial, Some(UpdateChannel::Dev), Some(false));
        let parsed = softlock_core::Config::parse(&updated).expect("valid config");
        assert_eq!(parsed.update_channel(), UpdateChannel::Dev);
        assert!(!parsed.update_auto_check());
    }

    #[cfg(windows)]
    #[test]
    fn winhttp_fetches_from_local_server() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut line = String::new();
            let _ = BufReader::new(&stream).read_line(&mut line);
            let body = b"hello-updater";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.write_all(body);
        });
        let got = fetch_url_bytes(&format!("http://127.0.0.1:{port}/test"), 1024).expect("fetch");
        assert_eq!(got, b"hello-updater");
        let _ = server.join();
    }
}
