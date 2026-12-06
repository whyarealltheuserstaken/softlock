//! Seam 3 live Windows tests for background-app pausing (Efficiency mode & Suspend).

#![cfg(windows)]

use std::process::Command;
use std::time::{Duration, Instant};

use softlock_core::{PauseJournalEntry, PauseMode};
use softlock_service::pause::default_journal_path;
use softlock_service::pause::win::{
    pause_process, process_priority_class, resume_all_from_journal, resume_entry,
};
use windows::Win32::System::Threading::IDLE_PRIORITY_CLASS;

#[test]
fn efficiency_mode_throttles_live_probe_and_restores_exact_prior_state() {
    let dir = std::env::temp_dir().join(format!("softlock-seam3-eco-{}", std::process::id()));
    let journal = default_journal_path(&dir);

    let mut child = Command::new("cmd.exe")
        .args(["/c", "ping -n 30 127.0.0.1 >nul"])
        .spawn()
        .expect("spawn probe");
    let pid = child.id();
    let original_prio = process_priority_class(pid).expect("original priority");

    let started = Instant::now();
    let entry = pause_process(&journal, pid, "probe-eco.exe", PauseMode::Efficiency)
        .expect("pause in efficiency mode");
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "pause must never delay past 500 ms"
    );
    assert!(journal.is_file(), "journal must be flushed to disk");
    assert_eq!(
        process_priority_class(pid),
        Some(IDLE_PRIORITY_CLASS.0),
        "probe must read back IDLE_PRIORITY_CLASS while paused"
    );

    // Mismatched start time (reused PID) must never touch the live process.
    let reused = PauseJournalEntry {
        start_time_100ns: entry.start_time_100ns.saturating_add(1),
        ..entry.clone()
    };
    assert!(!resume_entry(&reused).expect("reused check"));
    assert_eq!(process_priority_class(pid), Some(IDLE_PRIORITY_CLASS.0));

    // Resuming from journal restores the exact original priority class.
    let failures = resume_all_from_journal(&journal);
    assert!(failures.is_empty(), "resume failures: {failures:?}");
    assert_eq!(process_priority_class(pid), Some(original_prio));

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn suspend_mode_stops_probe_heartbeat_and_resumes_on_unlock() {
    let dir = std::env::temp_dir().join(format!("softlock-seam3-susp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let journal = default_journal_path(&dir);
    let beat_file = dir.join("beats.txt");

    let script = format!(
        "while ($true) {{ Add-Content -Path '{}' -Value 'b'; Start-Sleep -Milliseconds 100 }}",
        beat_file.display()
    );
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .spawn()
        .expect("spawn heartbeat probe");
    let pid = child.id();

    // Wait for initial heartbeats
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_secs(10) {
        if let Ok(text) = std::fs::read_to_string(&beat_file)
            && text.lines().count() >= 2
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let before = std::fs::read_to_string(&beat_file)
        .unwrap_or_default()
        .lines()
        .count();
    assert!(before >= 2, "probe did not produce initial heartbeats");

    pause_process(&journal, pid, "probe-suspend.exe", PauseMode::Suspend).expect("suspend probe");
    std::thread::sleep(Duration::from_millis(200));
    let at_suspend = std::fs::read_to_string(&beat_file)
        .unwrap_or_default()
        .lines()
        .count();
    std::thread::sleep(Duration::from_millis(600));
    let during_suspend = std::fs::read_to_string(&beat_file)
        .unwrap_or_default()
        .lines()
        .count();
    assert_eq!(
        at_suspend, during_suspend,
        "suspended probe heartbeat must stay frozen"
    );

    let failures = resume_all_from_journal(&journal);
    assert!(failures.is_empty(), "resume failures: {failures:?}");

    let resume_wait = Instant::now();
    let mut after = during_suspend;
    while resume_wait.elapsed() < Duration::from_secs(5) {
        after = std::fs::read_to_string(&beat_file)
            .unwrap_or_default()
            .lines()
            .count();
        if after > during_suspend {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        after > during_suspend,
        "probe heartbeat must resume after unlock"
    );

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
}
