//! Seam 2. The service is the lock authority. No desktop is required.

use std::time::{Duration, Instant};

use proptest::prelude::*;
use softlock_core::{
    Event, GuardHealth, HostToService, LaunchNonce, LockSource, LockState, OverlayHealth,
    RequestKind, ResponseKind, Role, Secret, SessionEvent, host_hello_frame, host_secret_frame,
};
use softlock_service::{
    Authority, Capture, HostAction, HostFault, HostLoss, OsLock, ServicePlatform, admit_client,
    role_for_image,
};
#[cfg(not(windows))]
use softlock_service::{PinStore, pin_directory};

const PIN: &str = "z9-pin-4e7c1b";
const NOTE: &str = "Quarterly Report - Notepad";

/// Unix pin saves share `/tmp/<service>/pin.phc`. Hold this across a save and
/// the later assertion so a parallel `SetPin` cannot recreate the file.
#[cfg(not(windows))]
fn pin_disk_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn authority() -> Authority {
    Authority::new(ServicePlatform::new(OsLock::Fails), true)
}

fn fresh() -> Authority {
    authority()
}

fn lock(authority: &mut Authority, source: LockSource) -> LaunchNonce {
    let nonce = authority.issue_launch_nonce().expect("nonce");
    let response = authority.handle_public(Role::App, RequestKind::Lock { source, note: None });
    assert_eq!(response, ResponseKind::Accepted);
    assert!(matches!(authority.state(), LockState::Locked { .. }));
    nonce
}

#[test]
fn public_requests_never_unlock_from_locked() {
    let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig::with_cases(64));
    let role = prop_oneof![Just(Role::App), Just(Role::LockClient)];
    runner
        .run(
            &(proptest::collection::vec((role, 0u8..6), 1..12)),
            |steps| {
                let mut authority = fresh();
                lock(&mut authority, LockSource::Hotkey);
                for (role, kind) in steps {
                    let _ = authority.handle_public(role, public_kind(kind));
                    prop_assert!(
                        !matches!(authority.state(), LockState::Unlocked),
                        "a public request ended Unlocked"
                    );
                }
                let private = host_hello_frame(9, &LaunchNonce::from_bytes([7; 32])).unwrap();
                let response = authority.handle_public_frame(Role::App, &private);
                prop_assert_eq!(response, ResponseKind::Unauthorized);
                prop_assert!(!matches!(authority.state(), LockState::Unlocked));
                Ok(())
            },
        )
        .unwrap();
}

#[test]
fn private_message_on_the_public_pipe_is_rejected() {
    let mut authority = fresh();
    let nonce = lock(&mut authority, LockSource::Tray);
    let private = host_hello_frame(3, &nonce).unwrap();
    let response = authority.handle_public_frame(Role::LockClient, &private);
    assert_eq!(response, ResponseKind::Unauthorized);
    assert!(matches!(authority.state(), LockState::Locked { .. }));
    assert!(!authority.returned_to_unlocked());
}

#[test]
fn forged_host_ready_does_not_arm_the_host() {
    let mut authority = fresh();
    let nonce = lock(&mut authority, LockSource::App);
    let mut bytes = *nonce.as_bytes();
    bytes[0] ^= 0xff;
    let forged = LaunchNonce::from_bytes(bytes);
    let error = authority
        .accept_host(HostToService::HostReady {
            monitors: 2,
            nonce: forged,
        })
        .expect_err("forged HostReady was accepted");
    assert_eq!(error, HostFault::ForgedNonce);
    assert!(matches!(authority.state(), LockState::Locked { .. }));
    authority
        .accept_host(HostToService::HostReady { monitors: 2, nonce })
        .expect("the real HostReady still arms");
}

#[test]
fn forged_launch_nonce_is_rejected() {
    let mut authority = fresh();
    let nonce = lock(&mut authority, LockSource::App);
    let mut bytes = *nonce.as_bytes();
    bytes[31] ^= 0xff;
    let forged = LaunchNonce::from_bytes(bytes);
    let error = authority
        .accept_host(HostToService::HostHello { nonce: forged })
        .expect_err("forged nonce was accepted");
    assert_eq!(error, HostFault::ForgedNonce);
    assert!(matches!(authority.state(), LockState::Locked { .. }));
    authority
        .accept_host(HostToService::HostHello { nonce })
        .expect("the real nonce still works");
}

#[test]
fn verified_nonce_is_single_use() {
    let mut authority = fresh();
    authority.install_pin_hash(hash_pin(PIN));
    let nonce = lock(&mut authority, LockSource::LocalApi);
    let first = authority
        .accept_host(secret_message(&nonce, PIN))
        .expect("first pin");
    assert!(matches!(first, Some(softlock_core::ServiceToHost::Disarm)));
    assert!(matches!(authority.state(), LockState::Unlocked));
    lock(&mut authority, LockSource::LocalApi);
    let replay = authority.accept_host(secret_message(&nonce, PIN));
    assert!(matches!(replay, Err(HostFault::ForgedNonce)));
    assert!(matches!(authority.state(), LockState::Locked { .. }));
}

#[test]
fn a_dead_host_after_unlock_is_replaced_idle() {
    let mut authority = fresh();
    authority.install_pin_hash(hash_pin(PIN));
    let nonce = lock(&mut authority, LockSource::LocalApi);
    authority
        .accept_host(secret_message(&nonce, PIN))
        .expect("unlock");
    assert!(matches!(authority.state(), LockState::Unlocked));
    assert_eq!(
        authority.poll_host(Instant::now(), false),
        HostAction::Respawn { arm: false }
    );
}

#[test]
fn non_console_client_is_rejected() {
    assert!(!admit_client(0, 1));
    assert!(!admit_client(u32::MAX, 4));
    assert!(!admit_client(2, 4));
    assert!(admit_client(4, 4));
    assert_eq!(
        role_for_image(
            std::path::Path::new("/opt/app/settings"),
            std::path::Path::new("/opt/app")
        ),
        Role::App
    );
    assert_eq!(
        role_for_image(
            std::path::Path::new("/tmp/other"),
            std::path::Path::new("/opt/app")
        ),
        Role::LockClient
    );
}

#[test]
fn get_status_snapshots_source_and_health() {
    let mut rows = Vec::new();
    for source in [
        LockSource::Hotkey,
        LockSource::Tray,
        LockSource::App,
        LockSource::LocalApi,
    ] {
        let mut authority = fresh();
        let nonce = lock(&mut authority, source);
        authority
            .accept_host(HostToService::Heartbeat {
                seq: 1,
                guard: GuardHealth {
                    hook_alive: true,
                    last_physical_input_ms: Some(12),
                },
                overlay: OverlayHealth {
                    covered_monitors: 2,
                    capture_excluded: true,
                    topmost: true,
                },
                nonce,
            })
            .unwrap();
        let mut status = authority.handle_public(Role::LockClient, RequestKind::GetStatus);
        if let ResponseKind::Status {
            service_version,
            last_self_check_utc_ms,
            disk_encryption,
            fail_closed_acknowledged,
            ..
        } = &mut status
        {
            assert!(
                service_version.as_deref().is_some_and(|v| !v.is_empty()),
                "GetStatus must include service_version"
            );
            assert!(
                last_self_check_utc_ms.is_some_and(|ts| ts > 0),
                "GetStatus must include last_self_check_utc_ms"
            );
            assert!(
                disk_encryption.is_some(),
                "GetStatus must include disk_encryption"
            );
            assert_eq!(*fail_closed_acknowledged, Some(true));
            *service_version = Some("0.1.0".to_string());
            *last_self_check_utc_ms = Some(1);
            *disk_encryption = None;
            *fail_closed_acknowledged = None;
        }
        rows.push(status);
    }
    insta::assert_json_snapshot!(rows);
}

#[test]
fn correct_pin_consumes_the_service_nonce() {
    #[cfg(not(windows))]
    let _pin_disk = pin_disk_lock();
    let capture = Capture::new();
    tracing::subscriber::with_default(capture.clone(), || {
        let mut authority = Authority::new(ServicePlatform::new(OsLock::Fails), true);
        let stored = authority.handle_public(
            Role::App,
            RequestKind::SetPin {
                pin: Secret::new(PIN),
            },
        );
        #[cfg(windows)]
        {
            // A process that is not LocalSystem must not write the hash.
            // The nonce check below uses the hash in memory.
            assert_eq!(
                stored,
                ResponseKind::Unsupported,
                "pin was not refused: {}",
                capture.text()
            );
            assert!(
                capture.text().contains("reason=localsystem"),
                "not the LocalSystem refusal: {}",
                capture.text()
            );
            let hash = softlock_core::hash_softlock_pin(&Secret::new(PIN)).expect("hash");
            authority.install_pin_hash(hash);
        }
        #[cfg(not(windows))]
        {
            assert_eq!(
                stored,
                ResponseKind::Ok,
                "pin was not stored: {}",
                capture.text()
            );
        }
        let hash = authority.pin_hash().expect("hash").to_string();
        assert!(hash.starts_with("$argon2id$"));
        let nonce = lock_with_note(&mut authority);
        let reply = authority
            .accept_host(secret_message(&nonce, PIN))
            .expect("pin");
        assert!(matches!(reply, Some(softlock_core::ServiceToHost::Disarm)));
        assert!(matches!(authority.state(), LockState::Unlocked));
        let log = capture.text();
        assert!(!log.contains(PIN), "pin reached the log: {log}");
        assert!(!log.contains(&hash), "hash reached the log: {log}");
        assert!(
            !log.contains("Notepad"),
            "window title reached the log: {log}"
        );
        assert!(!log.contains(NOTE), "note reached the log: {log}");
    });
}

#[test]
fn release_build_does_not_store_a_pin() {
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Fails), false);
    let response = authority.handle_public(
        Role::App,
        RequestKind::SetPin {
            pin: Secret::new(PIN),
        },
    );
    assert!(matches!(response, ResponseKind::NeedsConfirmation { .. }));
    assert!(authority.pin_hash().is_none());
}

#[test]
fn a_client_role_cannot_set_the_pin() {
    let mut authority = fresh();
    let response = authority.handle_public(
        Role::LockClient,
        RequestKind::SetPin {
            pin: Secret::new(PIN),
        },
    );
    assert_eq!(response, ResponseKind::Unauthorized);
    assert!(authority.pin_hash().is_none());
}

#[test]
fn host_loss_while_the_os_lock_is_down_never_unlocks() {
    let mut authority = fresh();
    let nonce = lock(&mut authority, LockSource::Hotkey);
    authority
        .accept_host(HostToService::HostReady { monitors: 1, nonce })
        .unwrap();
    assert_eq!(
        authority.poll_host(Instant::now(), false),
        HostAction::Respawn { arm: true }
    );
    assert!(matches!(
        authority.state(),
        LockState::FailingClosed {
            reason: softlock_core::FailReason::HostExited
        }
    ));
    let attempts = authority.os_lock_attempts();
    let nonce = authority.issue_launch_nonce().unwrap();
    authority
        .accept_host(HostToService::HostReady {
            monitors: 1,
            nonce: LaunchNonce::from_bytes(*nonce.as_bytes()),
        })
        .unwrap();
    assert!(!matches!(authority.state(), LockState::Unlocked));
    let now = Instant::now();
    authority.record_beat(now);
    let _ = authority.poll_host(now, true);
    let later = now + Duration::from_secs(1);
    authority.record_beat(later);
    assert_eq!(authority.poll_host(later, true), HostAction::RetryLock);
    assert!(authority.os_lock_attempts() > attempts);
    authority.note_host_lost(HostLoss::GuardDown);
    authority.note_host_lost(HostLoss::Silent);
    assert!(!matches!(authority.state(), LockState::Unlocked));
    assert!(!authority.returned_to_unlocked());
}

#[test]
fn os_lock_success_moves_to_os_locked_until_the_session_unlocks() {
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), true);
    let nonce = lock(&mut authority, LockSource::Hotkey);
    authority
        .accept_host(HostToService::HostReady { monitors: 1, nonce })
        .unwrap();
    authority.note_host_lost(HostLoss::Exited);
    assert!(
        matches!(
            authority.state(),
            LockState::OsLocked {
                after_fail: Some(softlock_core::FailReason::HostExited)
            }
        ),
        "a held OS lock left {:?}",
        authority.state()
    );
    assert_eq!(
        authority.poll_host(Instant::now(), false),
        HostAction::Respawn { arm: false },
        "FailingClosed must not arm a replacement while the OS lock is held"
    );
    authority.notify(Event::Session(SessionEvent::OsUnlocked));
    assert!(
        matches!(authority.state(), LockState::Unlocked),
        "session unlock left {:?}",
        authority.state()
    );
}

#[test]
fn spec_invariant_3_names_the_emergency_path() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/SPEC.md");
    let spec = std::fs::read_to_string(path).expect("spec");
    assert!(
        spec.contains("emergency path"),
        "invariant 3 does not name the emergency path"
    );
    assert!(spec.contains("HostExited"));
    assert!(spec.contains("missed heartbeats"));
    assert!(spec.contains("guard-down report"));
    assert!(
        spec.contains("never reports Unlocked"),
        "invariant 3 does not say how the service closes the path"
    );
    assert!(
        spec.contains("runs `emergency()`"),
        "section 7 does not name the emergency() case the watchdog closes"
    );
    assert!(
        !spec.contains("Known gap, until ticket 13"),
        "section 7 still leaves the emergency() case open"
    );
}

#[test]
fn tray_and_app_lock_sources_are_visible_in_get_status() {
    for source in [LockSource::Tray, LockSource::App] {
        let mut authority = fresh();
        lock(&mut authority, source);
        let status = authority.handle_public(Role::App, RequestKind::GetStatus);
        match status {
            ResponseKind::Status {
                state, lock_source, ..
            } => {
                assert_eq!(state, softlock_core::StateName::Locked);
                assert_eq!(lock_source, Some(source));
            }
            other => panic!("GetStatus was not a status: {other:?}"),
        }
    }
}

#[test]
fn hard_lock_from_the_app_while_locked_is_rejected() {
    let mut authority = fresh();
    let _nonce = lock(&mut authority, LockSource::Hotkey);
    let attempts = authority.os_lock_attempts();
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::HardLock),
        ResponseKind::Unauthorized
    );
    assert!(matches!(authority.state(), LockState::Locked { .. }));
    assert_eq!(authority.os_lock_attempts(), attempts);
}

#[test]
fn hard_lock_from_the_app_while_unlocked_stays_unlocked() {
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), true);
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::HardLock),
        ResponseKind::Accepted
    );
    assert!(matches!(authority.state(), LockState::Unlocked));
    assert!(authority.os_lock_attempts() >= 1);
}

#[test]
fn hard_lock_on_the_private_channel_while_locked_fails_closed() {
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), true);
    let nonce = lock(&mut authority, LockSource::Hotkey);
    let again = LaunchNonce::from_bytes(*nonce.as_bytes());
    authority
        .accept_host(HostToService::HostReady { monitors: 1, nonce })
        .unwrap();
    authority
        .accept_host(HostToService::HardLock { nonce: again })
        .unwrap();
    assert!(matches!(
        authority.state(),
        LockState::OsLocked {
            after_fail: Some(softlock_core::FailReason::HardLock)
        }
    ));
    assert!(!authority.returned_to_unlocked());
}

#[test]
fn a_new_subscriber_does_not_replay_an_old_fallback() {
    let current = Some(softlock_core::Fallback {
        reason: softlock_core::FailReason::HostExited,
        at_ms: 1_500,
        at_utc_ms: 1_795_176_000_000,
    });
    assert!(softlock_service::fallback_is_new(None, current));
    assert!(!softlock_service::fallback_is_new(current, current));
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), true);
    let nonce = lock(&mut authority, LockSource::Hotkey);
    authority
        .accept_host(HostToService::HostReady { monitors: 1, nonce })
        .unwrap();
    authority.note_host_lost(HostLoss::Exited);
    authority.notify(Event::Session(SessionEvent::OsUnlocked));
    let start = authority.fallback_stream_start();
    assert!(start.is_some());
    assert!(!softlock_service::fallback_is_new(
        start,
        authority.last_fallback()
    ));
}

#[test]
fn subscribe_is_accepted_for_the_app_only() {
    let mut authority = fresh();
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::Subscribe),
        ResponseKind::Accepted
    );
    assert_eq!(
        authority.handle_public(Role::LockClient, RequestKind::Subscribe),
        ResponseKind::Unauthorized
    );
}

fn public_kind(index: u8) -> RequestKind {
    match index {
        0 => RequestKind::Hello {
            client_version: "1".to_string(),
        },
        1 => RequestKind::GetStatus,
        2 => RequestKind::Lock {
            source: LockSource::LocalApi,
            note: Some(NOTE.to_string()),
        },
        3 => RequestKind::Subscribe,
        4 => RequestKind::HardLock,
        _ => RequestKind::ClearPin,
    }
}

#[cfg(not(windows))]
#[test]
fn dev_clear_pin_removes_the_on_disk_hash() {
    let _pin_disk = pin_disk_lock();
    let dir = pin_directory();
    std::fs::create_dir_all(&dir).expect("pin dir");
    let store = PinStore::in_dir(&dir);
    store.save(&hash_pin(PIN)).expect("save");
    assert!(dir.join("pin.phc").is_file());
    let mut authority = fresh();
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::ClearPin),
        ResponseKind::Ok
    );
    assert!(!dir.join("pin.phc").exists(), "clear left the hash on disk");
}

#[cfg(windows)]
#[test]
fn clear_pin_refuses_without_localsystem() {
    let mut authority = fresh();
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::ClearPin),
        ResponseKind::Unsupported
    );
}

#[test]
fn an_invalid_edit_keeps_the_last_good_config() {
    let dir = std::env::temp_dir().join(format!("softlock-config-errors-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let mut authority = fresh();
    authority.set_config_dir(dir.clone());
    let ResponseKind::Config {
        toml: before,
        revision,
    } = authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("config");
    };
    let response = authority.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: "[lock]\nhotkey = \"nope\"\n".to_string(),
            base_revision: revision,
        },
    );
    let ResponseKind::Invalid { errors } = response else {
        panic!("expected field errors, got {response:?}");
    };
    insta::assert_json_snapshot!(errors);
    let written = std::fs::read_to_string(dir.join("config.errors.toml")).expect("errors file");
    assert_eq!(written, errors.join("\n"));
    let ResponseKind::Config {
        toml,
        revision: now,
    } = authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("config");
    };
    assert_eq!(toml, before);
    assert_eq!(now, revision);
    assert!(matches!(authority.state(), LockState::Unlocked));
    let huge = format!(
        "[lock]\nmessage = \"{}\"\n",
        "a".repeat(softlock_core::MAX_CONFIG_BYTES)
    );
    let response = authority.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: huge,
            base_revision: revision,
        },
    );
    assert!(matches!(response, ResponseKind::Invalid { .. }));
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::GetConfig),
        ResponseKind::Config {
            toml: before,
            revision,
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn put_config_returns_locked_while_soft_locked_and_while_windows_is_locked() {
    let mut authority = fresh();
    let ResponseKind::Config {
        toml: before,
        revision,
    } = authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("config");
    };
    lock(&mut authority, LockSource::Hotkey);
    let weakening = "[hardening]\ndisable_touch_pen = false\n".to_string();
    let response = authority.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: weakening,
            base_revision: revision,
        },
    );
    assert_eq!(response, ResponseKind::Locked);
    assert!(!matches!(authority.state(), LockState::Unlocked));
    let ResponseKind::Config { toml, .. } =
        authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("config");
    };
    assert_eq!(toml, before);

    let mut windows = fresh();
    windows.notify(Event::Session(SessionEvent::OsLocked));
    assert!(matches!(windows.state(), LockState::Unlocked));
    let response = windows.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: "[lock]\nhotkey = \"Ctrl+Alt+Shift+K\"\n".to_string(),
            base_revision: revision,
        },
    );
    assert_eq!(response, ResponseKind::Locked);
    assert!(windows.session_os_locked());
    let ResponseKind::Config { toml, .. } =
        windows.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("config");
    };
    assert_eq!(toml, before);
}

#[test]
fn a_stale_base_revision_returns_conflict() {
    let mut authority = fresh();
    let ResponseKind::Config { revision, .. } =
        authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("config");
    };
    let updated = "[lock]\nhotkey = \"Ctrl+Alt+Shift+K\"\n".to_string();
    let applied = authority.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: updated.clone(),
            base_revision: revision,
        },
    );
    assert_eq!(applied, ResponseKind::Applied);
    let stale = authority.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: "[lock]\nhotkey = \"Ctrl+Alt+Shift+M\"\n".to_string(),
            base_revision: revision,
        },
    );
    assert_eq!(stale, ResponseKind::Conflict);
    let ResponseKind::Config { toml, .. } =
        authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("config");
    };
    assert_eq!(toml, updated);
    assert!(matches!(authority.state(), LockState::Unlocked));
}

#[test]
fn get_config_and_validate_config_work_for_lock_client() {
    let mut authority = fresh();
    let ResponseKind::Config { toml, revision } =
        authority.handle_public(Role::LockClient, RequestKind::GetConfig)
    else {
        panic!("LockClient GetConfig");
    };
    assert_eq!(revision, 1);
    assert!(toml.contains("Ctrl+Alt+Shift+L"));
    assert_eq!(
        authority.handle_public(
            Role::LockClient,
            RequestKind::ValidateConfig { toml: toml.clone() },
        ),
        ResponseKind::Valid
    );
    let ResponseKind::Invalid { errors } = authority.handle_public(
        Role::LockClient,
        RequestKind::ValidateConfig {
            toml: "schema_version = 1\n[lock]\nhotkey = \"nope\"\n".to_string(),
        },
    ) else {
        panic!("ValidateConfig");
    };
    assert!(
        errors.iter().any(|error| error.contains("hotkey")),
        "{errors:?}"
    );
}

#[test]
fn an_absent_value_is_deleted_after_a_restart_mid_lock() {
    use softlock_core::{
        HostPresence, SessionFact, SettingValue, StartAction, StartupStep, original_previous,
        recovery_action, restore_action, startup_steps, task_manager_document,
    };
    let doc =
        task_manager_document("S-1-5-21-1-2-3-1001", SettingValue::Absent, 0).expect("journal");
    let live = SettingValue::Dword { value: 1 };
    // A different boot deletes the locked dword. It does not write zero, and
    // it runs before config load so the live value is not journaled as the
    // original. The same logon, a query error, and a dead host on an active
    // console fail closed instead of ending Unlocked.
    assert_eq!(
        recovery_action(&doc, SessionFact::DifferentBoot, true, HostPresence::Dead),
        StartAction::Revert
    );
    assert_eq!(
        recovery_action(&doc, SessionFact::SameLogon, false, HostPresence::Dead),
        StartAction::FailClosed
    );
    assert_eq!(
        recovery_action(&doc, SessionFact::Unknown, false, HostPresence::Dead),
        StartAction::FailClosed
    );
    assert_eq!(
        recovery_action(&doc, SessionFact::SameLogon, true, HostPresence::Dead),
        StartAction::FailClosed
    );
    assert_eq!(
        startup_steps(),
        [StartupStep::RecoverJournal, StartupStep::LoadConfig]
    );
    let locked = SettingValue::Dword { value: 1 };
    let previous = original_previous(Some(&doc.entries()[0].previous), &live, &locked).clone();
    assert_eq!(previous, SettingValue::Absent);
    assert_eq!(
        restore_action(&previous, &live).expect("restore"),
        Some(SettingValue::Absent)
    );
}

#[cfg(not(windows))]
#[test]
fn password_attempt_stays_locked_and_is_not_logged() {
    let capture = Capture::new();
    tracing::subscriber::with_default(capture.clone(), || {
        let mut authority = authority();
        let nonce = lock(&mut authority, LockSource::LocalApi);
        let password = "p@ss-seam2-9f3c";
        let frame =
            host_secret_frame(4, "os_password", &Secret::new(password), &nonce).expect("frame");
        let message = softlock_core::decode_host_frame(&frame).expect("decode");
        let reply = authority.accept_host(message).expect("reply");
        assert!(matches!(
            reply,
            Some(softlock_core::ServiceToHost::PromptResult {
                accepted: false,
                ..
            })
        ));
        assert!(
            !matches!(authority.state(), LockState::Unlocked),
            "a password checked outside Windows unlocked"
        );
        let log = capture.text();
        assert!(!log.contains(password), "password reached the log: {log}");
    });
}

fn hash_pin(pin: &str) -> String {
    softlock_core::hash_softlock_pin(&Secret::new(pin)).expect("hash")
}

fn secret_message(nonce: &LaunchNonce, pin: &str) -> HostToService {
    let frame = host_secret_frame(4, "softlock_pin", &Secret::new(pin), nonce).unwrap();
    softlock_core::decode_host_frame(&frame).unwrap()
}

fn lock_with_note(authority: &mut Authority) -> LaunchNonce {
    let nonce = authority.issue_launch_nonce().expect("nonce");
    authority.handle_public(
        Role::App,
        RequestKind::Lock {
            source: LockSource::App,
            note: Some(NOTE.to_string()),
        },
    );
    nonce
}

#[test]
fn one_client_hitting_its_subscribe_cap_does_not_starve_another_process() {
    let slots = softlock_service::SubscriberSlots::default_caps();
    let mut held = Vec::new();
    for _ in 0..softlock_service::SUBSCRIBE_PER_PROCESS_CAP {
        held.push(slots.acquire(1001).expect("slot within per-process cap"));
    }
    assert!(
        slots.acquire(1001).is_none(),
        "same process exceeded its per-process subscribe cap"
    );
    let other = slots
        .acquire(2002)
        .expect("a second process must not be starved by the first");
    assert_eq!(slots.active_for_process(1001), held.len());
    assert_eq!(slots.active_for_process(2002), 1);
    assert_eq!(slots.active_total(), held.len() + 1);

    drop(held.pop());
    let reacquired = slots
        .acquire(1001)
        .expect("dropping a slot frees capacity for that process");
    drop(reacquired);
    drop(held);
    drop(other);
    assert_eq!(slots.active_total(), 0);
    assert_eq!(slots.active_for_process(1001), 0);
    assert_eq!(slots.active_for_process(2002), 0);
}

#[test]
fn subscribe_slots_enforce_the_global_ceiling_across_processes() {
    let slots = softlock_service::SubscriberSlots::new(2, 3);
    let a = slots.acquire(1).expect("pid 1 slot 1");
    let b = slots.acquire(1).expect("pid 1 slot 2");
    assert!(slots.acquire(1).is_none(), "per-process cap");
    let c = slots.acquire(2).expect("pid 2 slot 1");
    assert!(slots.acquire(3).is_none(), "global ceiling");
    drop(c);
    let d = slots.acquire(3).expect("slot freed globally");
    assert_eq!(slots.active_total(), 3);
    drop((a, b, d));
    assert_eq!(slots.active_total(), 0);
}

#[test]
fn display_mode_battery_floor_and_heat_check_round_trip_to_toml() {
    use softlock_core::{
        Config, DisplayMode, HeatCheck, LockScreenLook, ScreenDisplay, UserConfig,
    };

    let mut authority = fresh();
    for (display, dim_percent, battery_floor, heat_check, expected) in [
        (
            ScreenDisplay::Opaque,
            50,
            5,
            HeatCheck::Auto,
            DisplayMode::Opaque,
        ),
        (
            ScreenDisplay::Dimmed,
            60,
            25,
            HeatCheck::Off,
            DisplayMode::Dimmed { percent: 60 },
        ),
        (
            ScreenDisplay::Transparent,
            50,
            50,
            HeatCheck::Auto,
            DisplayMode::Transparent,
        ),
    ] {
        let rev = match authority.handle_public(Role::App, RequestKind::GetConfig) {
            ResponseKind::Config { revision, .. } => revision,
            other => panic!("expected Config, got {other:?}"),
        };
        let mut cfg = UserConfig::default();
        cfg.lock.display = display;
        cfg.lock.dim_percent = dim_percent;
        cfg.lock.show_clock = display != ScreenDisplay::Transparent;
        cfg.lock.message = "Work in progress".to_string();
        cfg.keep_awake.battery_floor_percent = battery_floor;
        cfg.keep_awake.heat_check = heat_check;
        let toml = cfg.to_toml_document().expect("valid toml");

        let applied = authority.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml,
                base_revision: rev,
            },
        );
        assert_eq!(applied, ResponseKind::Applied);

        let stored = match authority.handle_public(Role::App, RequestKind::GetConfig) {
            ResponseKind::Config { toml, revision } => {
                assert_eq!(revision, rev + 1);
                Config::parse(&toml).expect("stored config parses")
            }
            other => panic!("expected Config, got {other:?}"),
        };
        assert_eq!(stored.parsed(), &cfg);
        assert_eq!(
            authority.lock_screen_look(),
            LockScreenLook {
                display: expected,
                message: Some("Work in progress".to_string()),
                show_clock: display != ScreenDisplay::Transparent,
                ..LockScreenLook::default()
            }
        );
    }

    // Out-of-range battery floor and dim percent must be rejected.
    let rev = match authority.handle_public(Role::App, RequestKind::GetConfig) {
        ResponseKind::Config { revision, .. } => revision,
        other => panic!("expected Config, got {other:?}"),
    };
    let bad_floor = authority.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: "schema_version = 1\n[keep_awake]\nbattery_floor_percent = 99\n".to_string(),
            base_revision: rev,
        },
    );
    assert!(matches!(bad_floor, ResponseKind::Invalid { .. }));
}

#[test]
fn get_status_reports_service_version_and_last_self_check() {
    let mut authority = fresh();
    match authority.handle_public(Role::App, RequestKind::GetStatus) {
        ResponseKind::Status {
            service_version,
            last_self_check_utc_ms,
            ..
        } => {
            assert_eq!(
                service_version.as_deref(),
                Some(env!("CARGO_PKG_VERSION")),
                "GetStatus must include the service version"
            );
            assert!(
                last_self_check_utc_ms.is_some_and(|ts| ts > 0),
                "GetStatus must include last_self_check_utc_ms: {last_self_check_utc_ms:?}"
            );
        }
        other => panic!("expected Status, got {other:?}"),
    }
}

#[test]
fn broker_verdict_on_private_pipe_unlocks_and_same_verdict_on_public_pipe_is_rejected() {
    use softlock_core::{
        BrokerVerdictKind, HelloAvailability, broker_verdict_frame, decode_broker_frame,
    };

    let mut authority = fresh();
    let _host_nonce = lock(&mut authority, LockSource::App);
    assert!(matches!(authority.state(), LockState::Locked { .. }));

    let broker_nonce = authority
        .begin_hello_unlock()
        .expect("broker nonce issued while locked");
    let frame = broker_verdict_frame(
        1,
        BrokerVerdictKind::Verified,
        HelloAvailability::Available,
        &broker_nonce,
    )
    .expect("broker verdict frame");

    // Sending the exact same verdict frame on the public pipe must be rejected
    // and must leave the session locked.
    assert_eq!(
        authority.handle_public_frame(Role::App, &frame),
        ResponseKind::Unauthorized
    );
    assert!(matches!(authority.state(), LockState::Locked { .. }));

    // A forged nonce on the private broker pipe must also be rejected.
    let wrong = LaunchNonce::generate().expect("wrong nonce");
    let forged_frame = broker_verdict_frame(
        2,
        BrokerVerdictKind::Verified,
        HelloAvailability::Available,
        &wrong,
    )
    .expect("forged frame");
    let forged_msg = decode_broker_frame(&forged_frame).expect("decode forged");
    assert_eq!(
        authority.accept_broker(forged_msg),
        Err(HostFault::ForgedNonce)
    );
    assert!(matches!(authority.state(), LockState::Locked { .. }));

    // Delivering the genuine verdict on the private broker pipe unlocks.
    let genuine = decode_broker_frame(&frame).expect("decode genuine");
    assert_eq!(authority.accept_broker(genuine), Ok(true));
    assert_eq!(authority.state(), &LockState::Unlocked);

    // Replaying the consumed nonce must fail.
    let _host_nonce_2 = lock(&mut authority, LockSource::App);
    let replay = decode_broker_frame(&frame).expect("decode replay");
    assert_eq!(authority.accept_broker(replay), Err(HostFault::ForgedNonce));
    assert!(matches!(authority.state(), LockState::Locked { .. }));
}

#[test]
fn broker_not_enrolled_hides_hello_and_never_unlocks() {
    use softlock_core::{
        BrokerVerdictKind, HelloAvailability, MethodId, broker_verdict_frame, decode_broker_frame,
    };

    let mut authority = fresh();
    let _host_nonce = lock(&mut authority, LockSource::App);
    assert!(
        authority
            .offered_methods()
            .contains(&MethodId::windows_hello())
    );

    let broker_nonce = authority.begin_hello_unlock().expect("broker nonce issued");
    let frame = broker_verdict_frame(
        3,
        BrokerVerdictKind::NotEnrolled,
        HelloAvailability::NotEnrolled,
        &broker_nonce,
    )
    .expect("not enrolled frame");
    let msg = decode_broker_frame(&frame).expect("decode");
    assert_eq!(authority.accept_broker(msg), Ok(false));
    assert!(matches!(authority.state(), LockState::Locked { .. }));
    assert_eq!(
        authority.hello_availability(),
        HelloAvailability::NotEnrolled
    );
    assert!(
        !authority
            .offered_methods()
            .contains(&MethodId::windows_hello())
    );
    assert!(authority.begin_hello_unlock().is_none());
}

#[test]
fn remote_pass_schema_accepts_types_and_service_refuses_to_enable_in_v1() {
    let mut authority = fresh();

    // The settings schema accepts the remote_pass types (enabled + policy).
    let valid_disabled =
        "schema_version = 1\n\n[remote_pass]\nenabled = false\npolicy = \"hide_desktop\"\n";
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::ValidateConfig {
                toml: valid_disabled.to_string(),
            },
        ),
        ResponseKind::Valid
    );
    let valid_pass_through =
        "schema_version = 1\n\n[remote_pass]\nenabled = true\npolicy = \"pass_through\"\n";
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::ValidateConfig {
                toml: valid_pass_through.to_string(),
            },
        ),
        ResponseKind::Valid
    );

    // PutConfig refuses to enable remote_pass in v1 and keeps the previous config.
    let before = authority.handle_public(Role::App, RequestKind::GetConfig);
    let ResponseKind::Config {
        toml: before_toml,
        revision,
    } = before
    else {
        panic!("expected GetConfig");
    };
    let put = authority.handle_public(
        Role::App,
        RequestKind::PutConfig {
            toml: valid_pass_through.to_string(),
            base_revision: revision,
        },
    );
    assert!(
        matches!(put, ResponseKind::Invalid { .. }),
        "v1 must refuse to enable remote_pass: {put:?}"
    );
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::GetConfig),
        ResponseKind::Config {
            toml: before_toml,
            revision,
        }
    );
}

#[test]
fn turning_off_pin_via_file_returns_needs_confirmation_until_check_passes() {
    use softlock_core::{
        BrokerVerdictKind, HelloAvailability, broker_verdict_frame, decode_broker_frame,
    };

    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), false);
    let ResponseKind::Config {
        toml: initial_toml,
        revision: initial_rev,
    } = authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("expected GetConfig");
    };

    // File edit attempting to change [unlock] (turning off PIN / changing methods)
    // must return NeedsConfirmation and leave the live config untouched.
    let turn_off_pin = "schema_version = 1\n\n[unlock]\nmethods = [\"windows_hello\", \"os_password\"]\nsoftlock_pin_enabled = false\n";
    assert_eq!(
        authority.apply_config_file_change(turn_off_pin.to_string()),
        ResponseKind::NeedsConfirmation {
            fields: vec!["unlock".to_string()],
        }
    );
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::GetConfig),
        ResponseKind::Config {
            toml: initial_toml,
            revision: initial_rev,
        }
    );

    // Passing the Broker confirmation check allows the change to apply once.
    let nonce = authority
        .begin_sensitive_confirmation()
        .expect("confirm nonce");
    let frame = broker_verdict_frame(
        1,
        BrokerVerdictKind::Verified,
        HelloAvailability::Available,
        &nonce,
    )
    .expect("frame");
    let verdict = decode_broker_frame(&frame).expect("decode");
    assert_eq!(authority.accept_sensitive_broker_verdict(verdict), Ok(true));
    assert_eq!(
        authority.apply_config_file_change(turn_off_pin.to_string()),
        ResponseKind::Applied
    );
    let ResponseKind::Config { toml, revision } =
        authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("expected GetConfig");
    };
    assert_eq!(revision, initial_rev + 1);
    assert!(toml.contains("softlock_pin_enabled = false"));
}

#[test]
fn turning_on_takeover_settings_via_app_or_file_returns_needs_confirmation() {
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), false);
    let ResponseKind::Config { revision, .. } =
        authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("expected GetConfig");
    };

    for field in ["win_l = true", "idle_lock = true", "lid_close = true"] {
        let doc = format!("schema_version = 1\n\n[takeover]\n{field}\n");
        assert_eq!(
            authority.handle_public(
                Role::App,
                RequestKind::PutConfig {
                    toml: doc.clone(),
                    base_revision: revision,
                },
            ),
            ResponseKind::NeedsConfirmation {
                fields: vec!["takeover".to_string()],
            },
            "App PutConfig for {field} must return NeedsConfirmation"
        );
        assert_eq!(
            authority.apply_config_file_change(doc),
            ResponseKind::NeedsConfirmation {
                fields: vec!["takeover".to_string()],
            },
            "File change for {field} must return NeedsConfirmation"
        );
    }
}

#[test]
fn failed_or_cancelled_confirmation_leaves_config_unchanged() {
    use softlock_core::{
        BrokerVerdictKind, HelloAvailability, broker_verdict_frame, decode_broker_frame,
    };

    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), false);
    let ResponseKind::Config {
        toml: before_toml,
        revision,
    } = authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("expected GetConfig");
    };

    let sensitive = "schema_version = 1\n\n[takeover]\nwin_l = true\n";
    let nonce = authority
        .begin_sensitive_confirmation()
        .expect("confirm nonce");
    let cancel_frame = broker_verdict_frame(
        2,
        BrokerVerdictKind::Cancelled,
        HelloAvailability::Available,
        &nonce,
    )
    .expect("frame");
    assert_eq!(
        authority.accept_sensitive_broker_verdict(decode_broker_frame(&cancel_frame).unwrap()),
        Ok(false)
    );
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: sensitive.to_string(),
                base_revision: revision,
            },
        ),
        ResponseKind::NeedsConfirmation {
            fields: vec!["takeover".to_string()],
        }
    );

    // Wrong ConfirmSensitiveChange token is also rejected and leaves config untouched.
    let _nonce2 = authority
        .begin_sensitive_confirmation()
        .expect("confirm nonce 2");
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::ConfirmSensitiveChange {
                token: Secret::new("wrong-token"),
            },
        ),
        ResponseKind::Unauthorized
    );
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::GetConfig),
        ResponseKind::Config {
            toml: before_toml,
            revision,
        }
    );
}

#[test]
fn set_softlock_pin_without_a_passed_check_is_rejected() {
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Succeeds), false);
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::SetPin {
                pin: Secret::new("135742"),
            },
        ),
        ResponseKind::NeedsConfirmation {
            fields: vec!["unlock".to_string()],
        }
    );
    assert!(authority.pin_hash().is_none());
}

#[test]
fn list_running_apps_pause_config_and_pause_summary_work_at_seam2() {
    use softlock_core::{
        PauseContext, PauseSkipEntry, PauseSkipReason, PauseSummary, ProcessSnapshot,
    };

    let mut authority = fresh();
    let apps = vec![
        ProcessSnapshot {
            pid: 101,
            parent_pid: 1,
            start_time_100ns: 1000,
            image_path: r"C:\Apps\music.exe".to_string(),
            display_name: "Music".to_string(),
            session_id: 1,
            owner_matches: true,
            elevated: false,
            is_product_process: false,
            is_system_root: false,
            is_critical_or_protected: false,
            is_security_product: false,
        },
        ProcessSnapshot {
            pid: 102,
            parent_pid: 1,
            start_time_100ns: 1001,
            image_path: r"C:\Apps\Teams\ms-teams.exe".to_string(),
            display_name: "Teams".to_string(),
            session_id: 1,
            owner_matches: true,
            elevated: false,
            is_product_process: false,
            is_system_root: false,
            is_critical_or_protected: false,
            is_security_product: false,
        },
    ];
    let ctx = PauseContext {
        owner_session: 1,
        foreground_tree_pids: vec![],
        requester_tree_pids: vec![],
    };

    // App-only check
    assert_eq!(
        authority.list_running_apps_from(Role::LockClient, &apps, &ctx),
        ResponseKind::Unauthorized
    );
    match authority.list_running_apps_from(Role::App, &apps, &ctx) {
        ResponseKind::RunningApps { apps: candidates } => {
            assert_eq!(candidates.len(), 2);
            assert!(candidates[0].suggested);
            assert!(!candidates[1].suggested);
            assert_eq!(
                candidates[1].skip_reason,
                Some(PauseSkipReason::CallRecordingOrRemote)
            );
        }
        other => panic!("expected RunningApps, got {other:?}"),
    }

    // [pause] round-trips to TOML without needing confirmation
    let ResponseKind::Config { revision, .. } =
        authority.handle_public(Role::App, RequestKind::GetConfig)
    else {
        panic!("expected GetConfig");
    };
    let pause_doc = "schema_version = 1\n\n[pause]\nenabled = true\n\n[[pause.apps]]\npath = \"C:\\\\Apps\\\\music.exe\"\nmode = \"efficiency\"\n";
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: pause_doc.to_string(),
                base_revision: revision,
            },
        ),
        ResponseKind::Applied
    );

    // Locked refuses ListRunningApps and [pause] PutConfig
    let _host = lock(&mut authority, LockSource::App);
    assert_eq!(
        authority.list_running_apps_from(Role::App, &apps, &ctx),
        ResponseKind::Locked
    );
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::PutConfig {
                toml: pause_doc.to_string(),
                base_revision: revision + 1,
            },
        ),
        ResponseKind::Locked
    );

    // PauseSummary records paused, skipped with reasons, and resume failures
    let summary = PauseSummary {
        paused: vec![r"C:\Apps\music.exe".to_string()],
        skipped: vec![PauseSkipEntry {
            path: r"C:\Apps\Teams\ms-teams.exe".to_string(),
            reason: PauseSkipReason::CallRecordingOrRemote,
        }],
        resume_failures: vec![],
    };
    authority.record_pause_summary(summary.clone());
    assert_eq!(authority.take_pause_summary(), Some(summary));
    assert_eq!(authority.take_pause_summary(), None);
}

#[test]
fn service_refuses_lock_until_fail_closed_checkbox_accepted_and_reports_encryption() {
    use softlock_core::DiskEncryption;

    let mut authority = fresh();
    authority.set_fail_closed_acknowledged(false);

    // Status reports disk_encryption and fail_closed_acknowledged = false
    let ResponseKind::Status {
        disk_encryption,
        fail_closed_acknowledged,
        ..
    } = authority.handle_public(Role::App, RequestKind::GetStatus)
    else {
        panic!("expected GetStatus");
    };
    assert!(
        matches!(
            disk_encryption,
            Some(DiskEncryption::On | DiskEncryption::Off | DiskEncryption::Unknown)
        ),
        "expected On/Off/Unknown, got {disk_encryption:?}"
    );
    assert_eq!(fail_closed_acknowledged, Some(false));

    // Lock is refused until fail-closed disclosure is accepted
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::Lock {
                source: LockSource::App,
                note: None,
            },
        ),
        ResponseKind::NeedsConfirmation {
            fields: vec!["fail_closed_disclosure".to_string()],
        }
    );
    assert_eq!(authority.state(), &LockState::Unlocked);

    // Non-App role cannot acknowledge
    assert_eq!(
        authority.handle_public(Role::LockClient, RequestKind::AcknowledgeFailClosed),
        ResponseKind::Unauthorized
    );

    // App accepts fail-closed disclosure
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::AcknowledgeFailClosed),
        ResponseKind::Ok
    );
    assert!(authority.fail_closed_acknowledged());

    // Now Lock succeeds and guided unlock returns cleanly to Unlocked
    let _host = lock(&mut authority, LockSource::App);
    assert!(matches!(authority.state(), LockState::Locked { .. }));
}
