//! Seam 3 MSI install, SCM recovery, refused uninstall while locked, and
//! clean before/after diff of services, files, registry, and scheduled tasks.
//!
//! Pure diff unit tests run on every Windows `cargo test`. The live MSI
//! lifecycle test runs only on GitHub-hosted runners when `SOFTLOCK_MSI_PATH`
//! is set by the `msi-install` workflow.

#![cfg(windows)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use softlock_core::{
    PRODUCT_DISPLAY_NAME, RequestKind, SERVICE_NAME, encode_frame, message_json, pipe_name,
    read_prefixed_frame, repair_entry_name, write_prefixed_frame,
};
use softlock_seam3::{RegistryRoot, RegistrySnapshot, diff_registry, snapshot_key};

#[derive(Clone, Debug, PartialEq, Eq)]
struct InstallSnapshot {
    service_present: bool,
    task_present: bool,
    files: BTreeSet<String>,
    registry: BTreeMap<String, RegistrySnapshot>,
}

fn diff_install(before: &InstallSnapshot, after: &InstallSnapshot) -> Vec<String> {
    let mut diffs = Vec::new();
    if before.service_present != after.service_present {
        diffs.push(format!(
            "service {SERVICE_NAME}: before={} after={}",
            before.service_present, after.service_present
        ));
    }
    if before.task_present != after.task_present {
        diffs.push(format!(
            "scheduled task {SERVICE_NAME}-restore: before={} after={}",
            before.task_present, after.task_present
        ));
    }
    for added in after.files.difference(&before.files) {
        diffs.push(format!("file added: {added}"));
    }
    for removed in before.files.difference(&after.files) {
        diffs.push(format!("file removed: {removed}"));
    }
    let keys: BTreeSet<&String> = before
        .registry
        .keys()
        .chain(after.registry.keys())
        .collect();
    for key in keys {
        let empty = RegistrySnapshot::empty();
        let left = before.registry.get(key).unwrap_or(&empty);
        let right = after.registry.get(key).unwrap_or(&empty);
        let diff = diff_registry(left, right);
        if !diff.is_empty() {
            diffs.push(format!("registry {key}: {diff:?}"));
        }
    }
    diffs
}

fn capture_install_snapshot() -> InstallSnapshot {
    let service_present = service_exists();
    let task_present = scheduled_task_exists();
    let mut files = BTreeSet::new();
    for root in tracked_paths() {
        collect_paths(&root, &mut files);
    }
    let mut registry = BTreeMap::new();
    let watched = [
        (
            "HKLM\\Run",
            RegistryRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        ),
        (
            "HKLM\\Installer",
            RegistryRoot::LocalMachine,
            &format!(r"Software\{SERVICE_NAME}\Installer"),
        ),
        (
            "HKLM\\SystemPolicies",
            RegistryRoot::LocalMachine,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
        ),
        (
            "HKCU\\SystemPolicies",
            RegistryRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Policies\System",
        ),
        (
            "HKCU\\ExplorerPolicies",
            RegistryRoot::CurrentUser,
            r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        ),
    ];
    for (label, root, key) in watched {
        if let Ok(snap) = snapshot_key(root, key) {
            registry.insert(label.to_string(), snap);
        }
    }
    InstallSnapshot {
        service_present,
        task_present,
        files,
        registry,
    }
}

fn tracked_paths() -> Vec<PathBuf> {
    let program_files =
        std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string());
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let start_menu = PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs");
    vec![
        PathBuf::from(&program_files).join(PRODUCT_DISPLAY_NAME),
        start_menu.join(PRODUCT_DISPLAY_NAME),
        start_menu.join(format!("{}.cmd", repair_entry_name())),
        PathBuf::from(&system_root)
            .join(r"System32\config\systemprofile\AppData\Local")
            .join(SERVICE_NAME),
    ]
}

fn collect_paths(root: &Path, out: &mut BTreeSet<String>) {
    if !root.exists() {
        return;
    }
    out.insert(root.to_string_lossy().to_ascii_lowercase());
    if root.is_dir()
        && let Ok(entries) = fs::read_dir(root)
    {
        for entry in entries.flatten() {
            collect_paths(&entry.path(), out);
        }
    }
}

fn service_exists() -> bool {
    let Ok(output) = Command::new("sc.exe")
        .args(["query", SERVICE_NAME])
        .output()
    else {
        return false;
    };
    output.status.success()
}

fn service_running_pid() -> Option<u32> {
    let output = Command::new("sc.exe")
        .args(["queryex", SERVICE_NAME])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !text.contains("RUNNING") {
        return None;
    }
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("PID")
            && let Some((_, value)) = rest.split_once(':')
            && let Ok(pid) = value.trim().parse::<u32>()
            && pid > 0
        {
            return Some(pid);
        }
    }
    None
}

fn scheduled_task_exists() -> bool {
    let task = format!("{SERVICE_NAME}-restore");
    let Ok(output) = Command::new("schtasks.exe")
        .args(["/Query", "/TN", &task])
        .output()
    else {
        return false;
    };
    output.status.success()
}

fn wait_until(timeout: Duration, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    check()
}

fn msiexec(args: &[&str]) -> std::process::Output {
    Command::new("msiexec.exe")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run msiexec.exe")
}

fn read_msi_log_excerpt(path: &Path) -> String {
    let Ok(bytes) = fs::read(path) else {
        return "<log missing>".to_string();
    };
    let text = if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else if bytes.len() >= 4 && bytes[1] == 0 && bytes[3] == 0 {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let lines: Vec<&str> = text.lines().collect();
    if let Some(pos) = lines
        .iter()
        .position(|line| line.contains("Return value 3"))
    {
        let start = pos.saturating_sub(25);
        let end = (pos + 10).min(lines.len());
        return lines[start..end].join("\n");
    }
    let start = lines.len().saturating_sub(40);
    lines[start..].join("\n")
}

fn transact_pipe(id: u64, kind: &RequestKind) -> Result<String, String> {
    let json = message_json(id, kind).map_err(|_| "encode json".to_string())?;
    let frame = encode_frame(&json).map_err(|_| "encode frame".to_string())?;
    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name())
        .map_err(|err| format!("open pipe: {err}"))?;
    write_prefixed_frame(&mut pipe, &frame).map_err(|_| "write frame".to_string())?;
    let reply = read_prefixed_frame(&mut pipe).map_err(|_| "read frame".to_string())?;
    Ok(String::from_utf8_lossy(&reply[4..]).to_string())
}

fn runner_allowed() -> bool {
    std::env::var("GITHUB_ACTIONS").ok().as_deref() == Some("true")
        && std::env::var("RUNNER_ENVIRONMENT").ok().as_deref() == Some("github-hosted")
}

fn configure_test_service_env(type_pin_path: &Path, dev_app: bool) {
    let mut pairs = vec![
        "GITHUB_ACTIONS=true".to_string(),
        "RUNNER_ENVIRONMENT=github-hosted".to_string(),
        "SOFTLOCK_PRESENT_PHYSICAL=1".to_string(),
        format!("SOFTLOCK_TYPE_PIN={}", type_pin_path.display()),
    ];
    if dev_app {
        pairs.push("SOFTLOCK_DEV_APP=1".to_string());
    }
    let data = pairs.join("\\0");
    let key = format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{SERVICE_NAME}");
    let status = Command::new("reg.exe")
        .args([
            "add",
            &key,
            "/v",
            "Environment",
            "/t",
            "REG_MULTI_SZ",
            "/d",
            &data,
            "/f",
        ])
        .status()
        .expect("reg add Environment");
    assert!(status.success(), "failed to set service Environment");
}

fn service_is_stopped() -> bool {
    let Ok(output) = Command::new("sc.exe")
        .args(["query", SERVICE_NAME])
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    text.contains("STOPPED")
}

fn restart_service() {
    let _ = Command::new("sc.exe").args(["stop", SERVICE_NAME]).status();
    assert!(
        wait_until(Duration::from_secs(20), service_is_stopped),
        "service did not reach STOPPED state for env reload"
    );
    let started = Command::new("sc.exe")
        .args(["start", SERVICE_NAME])
        .status()
        .expect("sc start");
    assert!(started.success(), "sc start failed");
    assert!(
        wait_until(Duration::from_secs(20), || service_running_pid().is_some()),
        "service did not restart"
    );
}

#[test]
fn install_diff_reports_added_or_removed_services_files_registry_and_tasks() {
    let base = InstallSnapshot {
        service_present: false,
        task_present: false,
        files: BTreeSet::new(),
        registry: BTreeMap::new(),
    };
    assert!(diff_install(&base, &base).is_empty());

    let mut dirty = base.clone();
    dirty.service_present = true;
    dirty.task_present = true;
    dirty
        .files
        .insert(r"c:\program files\example\a.exe".to_string());
    let diffs = diff_install(&base, &dirty);
    assert_eq!(diffs.len(), 3, "{diffs:?}");
    assert!(diffs.iter().any(|d| d.contains("service")));
    assert!(diffs.iter().any(|d| d.contains("scheduled task")));
    assert!(diffs.iter().any(|d| d.contains("file added")));
}

#[test]
fn msi_install_lock_refused_uninstall_scm_recovery_and_clean_uninstall() {
    let Ok(msi_path) = std::env::var("SOFTLOCK_MSI_PATH") else {
        return;
    };
    assert!(
        runner_allowed(),
        "refusing live MSI install test outside GitHub-hosted runners"
    );

    let base_temp = std::env::var_os("RUNNER_TEMP")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let log_dir = base_temp.join("softlock-msi-test");
    let _ = fs::create_dir_all(&log_dir);
    let before = capture_install_snapshot();

    // 1. Silent install.
    let install_log = log_dir.join("install.log");
    let install = msiexec(&[
        "/i",
        &msi_path,
        "/qn",
        "/l*v",
        install_log.to_str().unwrap(),
    ]);
    assert!(
        install.status.success(),
        "MSI install failed with {:?}; log {}:\n{}",
        install.status.code(),
        install_log.display(),
        read_msi_log_excerpt(&install_log)
    );
    assert!(
        wait_until(Duration::from_secs(20), || service_running_pid().is_some()),
        "installed service did not start"
    );
    let program_files =
        std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string());
    let install_dir = PathBuf::from(&program_files).join(PRODUCT_DISPLAY_NAME);
    for exe in [
        "softlock-service.exe",
        "softlock-lockhost.exe",
        "softlock-app.exe",
    ] {
        assert!(
            install_dir.join(exe).is_file(),
            "installed binary missing: {exe}"
        );
    }

    // 2. SCM crash recovery: kill the running service and confirm SCM restarts it.
    let first_pid = service_running_pid().expect("running service pid");
    let killed = Command::new("taskkill.exe")
        .args(["/F", "/PID", &first_pid.to_string()])
        .status()
        .expect("taskkill service");
    assert!(killed.success(), "taskkill failed");
    assert!(
        wait_until(Duration::from_secs(15), || {
            matches!(service_running_pid(), Some(pid) if pid != first_pid)
        }),
        "SCM recovery did not restart service after crash (old pid {first_pid})"
    );

    // 3. Configure the test PIN through an App-role session, then switch back
    // to LockClient role so lock is requested by a LockClient.
    let type_pin_req = log_dir.join("type-pin.request");
    let _ = fs::remove_file(&type_pin_req);
    configure_test_service_env(&type_pin_req, true);
    restart_service();
    assert!(
        wait_until(Duration::from_secs(15), || {
            transact_pipe(1, &RequestKind::GetStatus)
                .map(|r| r.contains("Unlocked"))
                .unwrap_or(false)
        }),
        "service pipe did not answer Unlocked"
    );
    let set_pin = transact_pipe(
        2,
        &RequestKind::SetPin {
            pin: softlock_core::Secret::new("135742"),
        },
    )
    .expect("SetPin");
    assert!(set_pin.contains("Ok"), "SetPin failed: {set_pin}");

    // Drop SOFTLOCK_DEV_APP so this test process acts as an ordinary LockClient.
    configure_test_service_env(&type_pin_req, false);
    restart_service();
    assert!(
        wait_until(Duration::from_secs(15), || {
            transact_pipe(3, &RequestKind::GetStatus)
                .map(|r| r.contains("Unlocked"))
                .unwrap_or(false)
        }),
        "service did not come up Unlocked for LockClient"
    );

    let locked = transact_pipe(
        4,
        &RequestKind::Lock {
            source: softlock_core::LockSource::LocalApi,
            note: None,
        },
    )
    .expect("LockClient Lock");
    assert!(
        locked.contains("Accepted"),
        "LockClient lock was not accepted: {locked}"
    );
    assert!(
        wait_until(Duration::from_secs(10), || {
            transact_pipe(5, &RequestKind::GetStatus)
                .map(|r| r.contains("\"state\":\"Locked\""))
                .unwrap_or(false)
        }),
        "service did not report Locked"
    );

    // 4. Uninstall while Locked must be refused and leave the lock intact.
    let refused_log = log_dir.join("uninstall-locked.log");
    let refused = msiexec(&[
        "/x",
        &msi_path,
        "/qn",
        "/l*v",
        refused_log.to_str().unwrap(),
    ]);
    assert!(
        !refused.status.success(),
        "MSI uninstall succeeded while Locked!"
    );
    assert!(
        service_running_pid().is_some(),
        "service stopped during refused uninstall"
    );
    let still_locked = transact_pipe(6, &RequestKind::GetStatus).expect("status after refusal");
    assert!(
        still_locked.contains("\"state\":\"Locked\""),
        "lock did not stay intact after refused uninstall: {still_locked}"
    );

    // 5. Unlock via the simulated-physical PIN typed into the Lock Host.
    fs::write(&type_pin_req, b"1").expect("write type-pin.request");
    assert!(
        wait_until(Duration::from_secs(20), || {
            transact_pipe(7, &RequestKind::GetStatus)
                .map(|r| r.contains("\"state\":\"Unlocked\""))
                .unwrap_or(false)
        }),
        "Lock Host PIN did not unlock"
    );

    // 6. Clean silent uninstall while Unlocked.
    let uninstall_log = log_dir.join("uninstall.log");
    let uninstall = msiexec(&[
        "/x",
        &msi_path,
        "/qn",
        "/l*v",
        uninstall_log.to_str().unwrap(),
    ]);
    assert!(
        uninstall.status.success(),
        "MSI uninstall failed with {:?}; log {}:\n{}",
        uninstall.status.code(),
        uninstall_log.display(),
        read_msi_log_excerpt(&uninstall_log)
    );

    let after = capture_install_snapshot();
    let diffs = diff_install(&before, &after);
    assert!(
        diffs.is_empty(),
        "MSI uninstall left artifacts behind:\n{}",
        diffs.join("\n")
    );

    // 7. If a clean release MSI was also built, verify silent install and clean
    // uninstall leave nothing behind on the release package too.
    if let Ok(release_msi) = std::env::var("SOFTLOCK_RELEASE_MSI_PATH") {
        let rel_install_log = log_dir.join("release-install.log");
        let rel_install = msiexec(&[
            "/i",
            &release_msi,
            "/qn",
            "/l*v",
            rel_install_log.to_str().unwrap(),
        ]);
        assert!(
            rel_install.status.success(),
            "release MSI install failed with {:?}:\n{}",
            rel_install.status.code(),
            read_msi_log_excerpt(&rel_install_log)
        );
        assert!(
            wait_until(Duration::from_secs(20), || service_running_pid().is_some()),
            "release MSI service did not start"
        );
        let rel_uninstall_log = log_dir.join("release-uninstall.log");
        let rel_uninstall = msiexec(&[
            "/x",
            &release_msi,
            "/qn",
            "/l*v",
            rel_uninstall_log.to_str().unwrap(),
        ]);
        assert!(
            rel_uninstall.status.success(),
            "release MSI uninstall failed with {:?}:\n{}",
            rel_uninstall.status.code(),
            read_msi_log_excerpt(&rel_uninstall_log)
        );
        let after_release = capture_install_snapshot();
        let rel_diffs = diff_install(&before, &after_release);
        assert!(
            rel_diffs.is_empty(),
            "release MSI uninstall left artifacts behind:\n{}",
            rel_diffs.join("\n")
        );
    }
}
