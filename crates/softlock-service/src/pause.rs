//! Crash-safe Windows background-app pauser (Efficiency mode / EcoQoS and Suspend).
//!
//! Every pause is written and `sync_all()`-flushed to the pause journal BEFORE
//! touching the target process. Resuming always checks PID + creation time so
//! a reused PID is never touched.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use softlock_core::PauseJournal;

pub const PAUSE_JOURNAL_FILE: &str = "pause-journal.json";

/// Persists `journal` durably (`sync_all`) before any process state is changed.
pub fn flush_journal(path: &Path, journal: &PauseJournal) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = journal
        .to_json()
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    {
        let mut file = File::create(&tmp)?;
        file.write_all(json.as_bytes())?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Reads the pause journal from disk, returning an empty journal if absent.
pub fn load_journal(path: &Path) -> std::io::Result<PauseJournal> {
    if !path.exists() {
        return Ok(PauseJournal::default());
    }
    let text = fs::read_to_string(path)?;
    PauseJournal::from_json(&text).map_err(|e| std::io::Error::other(e.to_string()))
}

pub fn default_journal_path(dir: &Path) -> PathBuf {
    dir.join(PAUSE_JOURNAL_FILE)
}

#[cfg(windows)]
pub mod win {
    use std::path::Path;

    use softlock_core::{
        PauseContext, PauseJournal, PauseJournalEntry, PauseMode, PauseSection, PauseSkipEntry,
        ProcessSnapshot, evaluate_pause_target, matches_journaled_process,
    };
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{
        GetPriorityClass, GetProcessTimes, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenProcess,
        OpenProcessToken, PROCESS_CREATION_FLAGS, PROCESS_NAME_WIN32,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
        PROCESS_SUSPEND_RESUME, ProcessPowerThrottling, QueryFullProcessImageNameW,
        SetPriorityClass, SetProcessInformation,
    };
    use windows::core::PWSTR;

    use super::{flush_journal, load_journal};

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtSuspendProcess(handle: *mut core::ffi::c_void) -> i32;
        fn NtResumeProcess(handle: *mut core::ffi::c_void) -> i32;
    }

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
    }

    /// Reads the process creation time (100ns intervals since 1601) for PID-reuse checks.
    pub fn process_start_time(pid: u32) -> Option<u64> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut created = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            let ok = GetProcessTimes(handle, &mut created, &mut exit, &mut kernel, &mut user);
            let _ = CloseHandle(handle);
            ok.ok()?;
            Some(filetime_to_u64(created))
        }
    }

    /// Reads the current priority class for a live process.
    pub fn process_priority_class(pid: u32) -> Option<u32> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let class = GetPriorityClass(handle);
            let _ = CloseHandle(handle);
            (class != 0).then_some(class)
        }
    }

    fn set_eco_qos(handle: HANDLE, enable: bool) -> std::io::Result<()> {
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        unsafe {
            SetProcessInformation(
                handle,
                ProcessPowerThrottling,
                (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
                std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            )
            .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))
        }
    }

    /// Journals and pauses one target process in either `Efficiency` or `Suspend` mode.
    /// The journal is flushed BEFORE the target process is modified.
    pub fn pause_process(
        journal_path: &Path,
        pid: u32,
        image_path: &str,
        mode: PauseMode,
    ) -> std::io::Result<PauseJournalEntry> {
        let start_time = process_start_time(pid)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "process gone"))?;
        let access = match mode {
            PauseMode::Efficiency => PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
            PauseMode::Suspend => PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SUSPEND_RESUME,
        };
        let handle = unsafe {
            OpenProcess(access, false, pid)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?
        };
        let prev_priority_class = unsafe {
            let class = GetPriorityClass(handle);
            if class == 0 {
                NORMAL_PRIORITY_CLASS.0
            } else {
                class
            }
        };
        let entry = PauseJournalEntry {
            pid,
            start_time_100ns: start_time,
            image_path: image_path.to_string(),
            mode,
            prev_eco_qos: false,
            prev_priority_class,
        };

        // Journal and flush FIRST before touching the process.
        let mut journal = load_journal(journal_path).unwrap_or_default();
        journal.record(entry.clone());
        if let Err(err) = flush_journal(journal_path, &journal) {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Err(err);
        }

        let applied = match mode {
            PauseMode::Efficiency => {
                let eco = set_eco_qos(handle, true);
                let prio = unsafe {
                    SetPriorityClass(handle, IDLE_PRIORITY_CLASS)
                        .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))
                };
                eco.and(prio)
            }
            PauseMode::Suspend => {
                let status = unsafe { NtSuspendProcess(handle.0) };
                if status == 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::other(format!(
                        "NtSuspendProcess: 0x{status:08X}"
                    )))
                }
            }
        };
        unsafe {
            let _ = CloseHandle(handle);
        }
        if let Err(err) = applied {
            // Undo the journal entry if the pause itself failed.
            journal.remove(entry.pid, entry.start_time_100ns);
            let _ = flush_journal(journal_path, &journal);
            return Err(err);
        }
        Ok(entry)
    }

    /// Resumes one journaled process only if its live PID + creation time match.
    /// Returns `Ok(true)` if resumed, `Ok(false)` if exited or PID was reused.
    pub fn resume_entry(entry: &PauseJournalEntry) -> std::io::Result<bool> {
        let Some(live_start) = process_start_time(entry.pid) else {
            return Ok(false);
        };
        if !matches_journaled_process(entry, entry.pid, live_start) {
            return Ok(false);
        }
        let access = match entry.mode {
            PauseMode::Efficiency => PROCESS_SET_INFORMATION,
            PauseMode::Suspend => PROCESS_SUSPEND_RESUME,
        };
        let handle = unsafe {
            OpenProcess(access, false, entry.pid)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?
        };
        let result = match entry.mode {
            PauseMode::Efficiency => {
                let eco = set_eco_qos(handle, entry.prev_eco_qos);
                let prio = unsafe {
                    SetPriorityClass(handle, PROCESS_CREATION_FLAGS(entry.prev_priority_class))
                        .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))
                };
                eco.and(prio)
            }
            PauseMode::Suspend => {
                let status = unsafe { NtResumeProcess(handle.0) };
                if status == 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::other(format!(
                        "NtResumeProcess: 0x{status:08X}"
                    )))
                }
            }
        };
        unsafe {
            let _ = CloseHandle(handle);
        }
        result.map(|()| true)
    }

    /// Resumes every entry in the pause journal and clears the journal on disk.
    /// Returns any image paths that failed to resume.
    pub fn resume_all_from_journal(journal_path: &Path) -> Vec<String> {
        let Ok(journal) = load_journal(journal_path) else {
            return Vec::new();
        };
        if journal.entries.is_empty() {
            return Vec::new();
        }
        let mut failures = Vec::new();
        for entry in &journal.entries {
            if resume_entry(entry).is_err() {
                failures.push(entry.image_path.clone());
            }
        }
        let _ = flush_journal(journal_path, &PauseJournal::default());
        failures
    }

    fn friendly_display_name(image_path: &str) -> String {
        let file = image_path.rsplit(['\\', '/']).next().unwrap_or(image_path);
        let stem = file
            .strip_suffix(".exe")
            .or_else(|| file.strip_suffix(".EXE"))
            .unwrap_or(file);
        let mut chars = stem.chars();
        match chars.next() {
            Some(first) if first.is_ascii_lowercase() => {
                format!("{}{}", first.to_ascii_uppercase(), chars.as_str())
            }
            _ => stem.to_string(),
        }
    }

    fn query_image_path(handle: HANDLE) -> Option<String> {
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .ok()?;
        }
        let len = usize::try_from(len).ok()?;
        if len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    fn is_process_elevated(handle: HANDLE) -> bool {
        let mut token = HANDLE::default();
        if unsafe { OpenProcessToken(handle, TOKEN_QUERY, &mut token) }.is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = unsafe {
            GetTokenInformation(
                token,
                TokenElevation,
                Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            )
        }
        .is_ok();
        let _ = unsafe { CloseHandle(token) };
        ok && elevation.TokenIsElevated != 0
    }

    /// Enumerates live user-session processes for `ListRunningApps` and lock-time pausing.
    /// When `include_system_and_product` is `false`, Windows system processes and this
    /// product's own binaries are omitted so the app picker stays focused on user applications.
    pub fn enumerate_session_processes(
        owner_session: u32,
        include_system_and_product: bool,
    ) -> Vec<ProcessSnapshot> {
        let snapshot = match unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) } {
            Ok(h) => h,
            Err(_) => return Vec::new(),
        };
        let system_root = std::env::var("SystemRoot")
            .unwrap_or_else(|_| r"C:\Windows".to_string())
            .to_ascii_lowercase();
        let system_root_prefix = if system_root.ends_with('\\') {
            system_root
        } else {
            format!("{system_root}\\")
        };
        let product_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_string_lossy().to_ascii_lowercase()));

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut out = Vec::new();
        if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
            loop {
                let pid = entry.th32ProcessID;
                let parent_pid = entry.th32ParentProcessID;
                if pid > 4 {
                    let mut session_id = u32::MAX;
                    let session_ok = unsafe { ProcessIdToSessionId(pid, &mut session_id) }.is_ok();
                    if session_ok
                        && session_id == owner_session
                        && let Ok(handle) =
                            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
                    {
                        if let Some(image_path) = query_image_path(handle) {
                            let lower = image_path.to_ascii_lowercase();
                            let is_system_root = lower.starts_with(&system_root_prefix);
                            let base_lower =
                                lower.rsplit(['\\', '/']).next().unwrap_or(lower.as_str());
                            let is_product_process = base_lower.starts_with("softlock")
                                || product_dir
                                    .as_deref()
                                    .is_some_and(|dir| lower.starts_with(dir));
                            if include_system_and_product
                                || (!is_system_root && !is_product_process)
                            {
                                let mut created = FILETIME::default();
                                let mut exit = FILETIME::default();
                                let mut kernel = FILETIME::default();
                                let mut user = FILETIME::default();
                                let start_time_100ns = unsafe {
                                    GetProcessTimes(
                                        handle,
                                        &mut created,
                                        &mut exit,
                                        &mut kernel,
                                        &mut user,
                                    )
                                }
                                .map(|()| filetime_to_u64(created))
                                .unwrap_or(0);
                                let elevated = is_process_elevated(handle);
                                let display_name = friendly_display_name(&image_path);
                                out.push(ProcessSnapshot {
                                    pid,
                                    parent_pid,
                                    start_time_100ns,
                                    image_path,
                                    display_name,
                                    session_id,
                                    owner_matches: true,
                                    elevated,
                                    is_product_process,
                                    is_system_root,
                                    is_critical_or_protected: false,
                                    is_security_product: false,
                                });
                            }
                        }
                        let _ = unsafe { CloseHandle(handle) };
                    }
                }
                if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                    break;
                }
            }
        }
        let _ = unsafe { CloseHandle(snapshot) };
        out.sort_by(|a, b| {
            a.display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase())
        });
        out
    }

    /// Pauses all running processes matching the user's configured `[pause]` apps.
    pub fn pause_configured_apps(
        journal_path: &Path,
        config: &PauseSection,
        owner_session: u32,
    ) -> (Vec<String>, Vec<PauseSkipEntry>) {
        if !config.enabled || config.apps.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let snapshots = enumerate_session_processes(owner_session, true);
        let ctx = PauseContext {
            owner_session,
            foreground_tree_pids: Vec::new(),
            requester_tree_pids: Vec::new(),
        };
        let mut paused = Vec::new();
        let mut skipped = Vec::new();
        for app in &config.apps {
            for snap in snapshots
                .iter()
                .filter(|s| s.image_path.eq_ignore_ascii_case(&app.path))
            {
                match evaluate_pause_target(snap, &ctx) {
                    Ok(()) => {
                        if pause_process(journal_path, snap.pid, &snap.image_path, app.mode).is_ok()
                            && !paused
                                .iter()
                                .any(|p: &String| p.eq_ignore_ascii_case(&snap.image_path))
                        {
                            paused.push(snap.image_path.clone());
                        }
                    }
                    Err(reason) => {
                        if !skipped
                            .iter()
                            .any(|e: &PauseSkipEntry| e.path.eq_ignore_ascii_case(&snap.image_path))
                        {
                            skipped.push(PauseSkipEntry {
                                path: snap.image_path.clone(),
                                reason,
                            });
                        }
                    }
                }
            }
        }
        (paused, skipped)
    }
}

#[cfg(test)]
mod tests {
    use softlock_core::{PauseJournalEntry, PauseMode, matches_journaled_process};

    use super::*;

    #[test]
    fn journal_round_trips_and_pid_reuse_is_detected() {
        let dir = std::env::temp_dir().join(format!(
            "softlock-pause-journal-test-{}",
            std::process::id()
        ));
        let path = default_journal_path(&dir);
        let mut journal = PauseJournal::default();
        let entry = PauseJournalEntry {
            pid: 4242,
            start_time_100ns: 1_000_000,
            image_path: r"C:\Apps\chat.exe".to_string(),
            mode: PauseMode::Efficiency,
            prev_eco_qos: false,
            prev_priority_class: 0x20,
        };
        journal.record(entry.clone());
        flush_journal(&path, &journal).expect("flush");
        let loaded = load_journal(&path).expect("load");
        assert_eq!(loaded.entries, vec![entry.clone()]);
        assert!(matches_journaled_process(&entry, 4242, 1_000_000));
        assert!(!matches_journaled_process(&entry, 4242, 2_000_000));
        let _ = fs::remove_dir_all(&dir);
    }
}
