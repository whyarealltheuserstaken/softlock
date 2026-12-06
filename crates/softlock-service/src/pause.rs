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

    use softlock_core::{PauseJournal, PauseJournalEntry, PauseMode, matches_journaled_process};
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows::Win32::System::Threading::{
        GetPriorityClass, GetProcessTimes, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenProcess,
        PROCESS_CREATION_FLAGS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SUSPEND_RESUME,
        ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
    };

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
        let mut failures = Vec::new();
        for entry in &journal.entries {
            if resume_entry(entry).is_err() {
                failures.push(entry.image_path.clone());
            }
        }
        let _ = flush_journal(journal_path, &PauseJournal::default());
        failures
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
