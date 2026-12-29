//! Seam 1. Lock core against the in-memory platform: state machine, backoff,
//! heartbeat, journal, and IPC. No operating-system lock is involved.

use std::time::Duration;

use proptest::prelude::*;
use proptest::string::string_regex;
use softlock_core::{
    ARM_STEP_TIMEOUT, ArmStep, Event, FailReason, FakePlatform, Fallback, GuardHealth,
    HEARTBEAT_INTERVAL, HEARTBEAT_MISSES_BEFORE_FAILURE, HardeningPlan, HeartbeatReport, IpcError,
    Journal, JournalEntry, LaunchNonce, LockController, LockSource, LockState, MAX_FRAME, MethodId,
    OverlayHealth, PlannedChange, PolicySetting, PolicySettings, PromptState, RequestKind,
    ResponseKind, Role, SERVICE_SILENCE_LIMIT, Secret, SessionEvent, SessionId, StateName,
    UNSUPPORTED_PLATFORM_MESSAGE, UnsupportedPlatform, Verdict, checked_body_len,
    journal_is_durable_before_apply,
};

fn started(platform: FakePlatform) -> LockController<FakePlatform> {
    LockController::new(platform)
}

fn locked_started() -> LockController<FakePlatform> {
    let mut controller = started(FakePlatform::new());
    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    assert!(
        matches!(controller.state(), LockState::Locked { .. }),
        "lock request should reach Locked, state is {:?}",
        controller.state()
    );
    controller
}

/// The backoff waits are longer than the heartbeat deadline, so a locked
/// controller has to keep reporting healthy while virtual time moves.
fn advance_while_locked(controller: &mut LockController<FakePlatform>, by: Duration) {
    let mut left = by;
    while !left.is_zero() {
        let chunk = if left > HEARTBEAT_INTERVAL {
            HEARTBEAT_INTERVAL
        } else {
            left
        };
        controller.handle(Event::AdvanceTime(chunk));
        if !matches!(controller.state(), LockState::Locked { .. }) {
            return;
        }
        let seq = controller.next_heartbeat_seq();
        controller.handle(Event::Heartbeat(HeartbeatReport {
            seq,
            guard: healthy_guard(),
            overlay: healthy_overlay(),
        }));
        left -= chunk;
    }
}

fn healthy_guard() -> GuardHealth {
    GuardHealth {
        hook_alive: true,
        last_physical_input_ms: None,
    }
}

fn healthy_overlay() -> OverlayHealth {
    OverlayHealth {
        covered_monitors: 1,
        capture_excluded: true,
        topmost: true,
    }
}

fn put_config(revision: u64) -> RequestKind {
    RequestKind::PutConfig {
        toml: "schema_version = 1\n".to_string(),
        base_revision: revision,
    }
}

fn verify(controller: &mut LockController<FakePlatform>) {
    controller.handle(Event::RequestHello);
    let nonce = controller.broker_nonce().expect("broker nonce");
    controller.handle(Event::Verified { nonce });
}

fn counter_nonce(value: u8) -> LaunchNonce {
    let mut bytes = [0u8; 32];
    bytes[0] = value;
    LaunchNonce::from_bytes(bytes)
}

/// One byte of the real broker nonce differs. The other 31 match, so a compare
/// that stops early or skips an end still has to reject this verdict.
fn flipped_broker_nonce_stays_locked(index: usize) {
    let mut controller = locked_started();
    controller.handle(Event::RequestHello);
    let nonce = controller.broker_nonce().expect("broker nonce");
    let mut bytes = *nonce.as_bytes();
    bytes[index] ^= 0x01;
    assert_ne!(bytes[index], nonce.as_bytes()[index]);
    assert_eq!(&bytes[..index], &nonce.as_bytes()[..index]);
    assert_eq!(&bytes[index + 1..], &nonce.as_bytes()[index + 1..]);

    controller.handle(Event::Verified {
        nonce: LaunchNonce::from_bytes(bytes),
    });
    assert!(
        matches!(controller.state(), LockState::Locked { .. }),
        "flipping byte {index} of the broker nonce must stay Locked, state is {:?}",
        controller.state()
    );
    assert!(
        !controller.returned_to_unlocked(),
        "flipping byte {index} unlocked"
    );

    controller.handle(Event::Verified { nonce });
    assert!(
        matches!(controller.state(), LockState::Unlocked),
        "the unflipped broker nonce must still verify"
    );
}

fn public(kind: RequestKind) -> Event {
    Event::Public {
        role: Role::App,
        kind,
    }
}

fn reject_config(controller: &mut LockController<FakePlatform>) {
    let before = controller.state().clone();
    let revision = controller.config_revision();
    controller.handle(public(put_config(revision)));
    assert_eq!(controller.state(), &before);
    assert_eq!(controller.last_response(), Some(&ResponseKind::Locked));
}

fn sample_requests() -> Vec<RequestKind> {
    vec![
        RequestKind::Hello {
            client_version: "0.1.0".to_string(),
        },
        RequestKind::GetStatus,
        RequestKind::Lock {
            source: LockSource::Tray,
            note: Some("agent".to_string()),
        },
        RequestKind::Lock {
            source: LockSource::App,
            note: None,
        },
        RequestKind::HardLock,
        RequestKind::GetConfig,
        RequestKind::ValidateConfig {
            toml: "schema_version = 1\n".to_string(),
        },
        RequestKind::PutConfig {
            toml: "schema_version = 1\n".to_string(),
            base_revision: 1,
        },
        RequestKind::ConfirmSensitiveChange {
            token: Secret::new("token"),
        },
        RequestKind::SetPin {
            pin: Secret::new("1234"),
        },
        RequestKind::ClearPin,
        RequestKind::Subscribe,
        RequestKind::CheckUpdate,
        RequestKind::InstallUpdate {
            version: "0.2.0".to_string(),
            confirm_downgrade: false,
            manifest_json: None,
            manifest_sig: None,
            artifact_path: None,
            artifact_sig: None,
        },
    ]
}

#[test]
fn locked_leaves_only_on_a_verified_broker_verdict() {
    for role in [Role::App, Role::LockClient] {
        for kind in sample_requests() {
            let mut controller = locked_started();
            let label = format!("{role:?} {kind:?}");
            controller.handle(Event::Public { role, kind });
            assert!(
                matches!(controller.state(), LockState::Locked { .. }),
                "{label} left the lock path for {:?}",
                controller.state()
            );
            assert!(
                !controller.returned_to_unlocked(),
                "{label} reached Unlocked"
            );
        }
    }

    let mut controller = locked_started();
    let event = public(RequestKind::SetPin {
        pin: Secret::new("1234"),
    });
    let rendered = format!("{event:?}");
    assert!(!rendered.contains("1234"));
    controller.handle(event);
    assert_redacted(&debug_output(&controller), "1234");

    let mut controller = locked_started();
    controller.handle(Event::Verified {
        nonce: counter_nonce(1),
    });
    assert!(
        matches!(controller.state(), LockState::Locked { .. }),
        "a Lock Host style counter nonce must not unlock"
    );
    assert!(
        !controller
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Unlocking { .. }))
    );

    let mut controller = locked_started();
    controller.handle(Event::RequestHello);
    assert!(controller.broker_launched());
    let nonce = controller.broker_nonce().expect("broker nonce");
    assert!(
        !is_counter_nonce(&nonce),
        "the broker nonce must come from a CSPRNG, not a counter"
    );
    controller.handle(Event::Verified {
        nonce: counter_nonce(1),
    });
    assert!(
        matches!(controller.state(), LockState::Locked { .. }),
        "a Lock Host verdict must not unlock"
    );
    controller.handle(Event::Verified { nonce });
    assert!(
        controller
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Unlocking { .. }))
    );
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(controller.rejection_log().len() == 1);
}

fn is_counter_nonce(nonce: &LaunchNonce) -> bool {
    let bytes = nonce.as_bytes();
    bytes[1..].iter().all(|byte| *byte == 0)
}

#[test]
fn verified_verdict_rejects_a_broker_nonce_flipped_only_in_the_last_byte() {
    flipped_broker_nonce_stays_locked(31);
}

#[test]
fn verified_verdict_rejects_a_broker_nonce_flipped_only_in_the_first_byte() {
    flipped_broker_nonce_stays_locked(0);
}

#[test]
fn secret_equality_uses_the_constant_time_comparison() {
    let pin = b"pin-value";
    assert_eq!(Secret::new(pin), Secret::new(pin));
    assert_ne!(Secret::new(pin), Secret::new(b"other-val"));
    assert_ne!(Secret::new(pin), Secret::new(b"pin-value-extra"));
    assert_ne!(Secret::new(b"pin-value-extra"), Secret::new(pin));
    assert_ne!(Secret::new(pin), Secret::new(b"pin-valuE"));

    let source = include_str!("../src/state.rs");
    let eq = function_body_after(source, "impl PartialEq for Secret", "fn eq(");
    // `len == len && constant_time_eq(...)` still skips the walk when the lengths differ.
    assert_eq!(
        trimmed_fn_body(eq),
        "constant_time_eq(&self.bytes, &other.bytes)",
        "Secret::eq must be only the constant-time call, body was {eq}"
    );
    let ct = function_body(source, "fn constant_time_eq(");
    assert!(
        !leaves_early(ct),
        "constant_time_eq must not return on the first mismatch, body was {ct}"
    );
    assert!(
        ct.contains("diff == 0"),
        "constant_time_eq must decide only after the full walk"
    );
}

fn trimmed_fn_body(body: &str) -> &str {
    body.trim()
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .unwrap_or(body)
        .trim()
}

fn leaves_early(body: &str) -> bool {
    body.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .any(|word| word == "return" || word == "break")
}

fn function_body_after<'a>(source: &'a str, marker: &str, signature: &str) -> &'a str {
    let region = source
        .find(marker)
        .map(|start| &source[start..])
        .unwrap_or_else(|| panic!("missing {marker}"));
    function_body(region, signature)
}

fn function_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("missing {signature}"));
    let rest = &source[start..];
    let open = rest.find('{').expect("function body");
    let mut depth = 0;
    for (index, byte) in rest[open..].bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[open..=open + index];
                }
            }
            _ => {}
        }
    }
    panic!("unclosed {signature}");
}

fn debug_output(controller: &LockController<FakePlatform>) -> String {
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {}",
        controller.rejection_log(),
        controller.visited(),
        controller.journal(),
        controller.notifications(),
        controller.last_response(),
        controller.failure_events(),
        controller.config_toml()
    )
}

fn assert_redacted(text: &str, secret: &str) {
    assert!(!text.contains(secret), "{text}");
}

#[test]
fn hardening_changes_are_journaled_before_they_are_applied() {
    let mut platform = FakePlatform::new();
    platform.set_setting(PolicySetting::DisableTaskMgr, "admin-set");
    let mut controller = started(platform);
    controller.handle(Event::LockRequested {
        source: LockSource::App,
    });

    let events = controller.platform().apply_events();
    assert!(
        journal_is_durable_before_apply(events),
        "fake did not see a durable journal before the settings changed: {events:?}"
    );
    let durable = events.iter().find_map(|event| match event {
        softlock_core::ApplyEvent::JournalDurable { entries, settings } => {
            Some((entries, settings))
        }
        _ => None,
    });
    let (durable_entries, settings_before) = durable.expect("durable journal event");
    assert!(
        durable_entries.iter().any(|entry| {
            entry.target == "DisableTaskMgr"
                && entry.previous.as_deref() == Some("admin-set")
                && entry.new_value == "1"
        }),
        "persisted journal did not contain the change before apply: {durable_entries:?}"
    );
    assert_eq!(
        settings_before
            .iter()
            .find(|(setting, _)| *setting == PolicySetting::DisableTaskMgr)
            .and_then(|(_, value)| value.as_deref()),
        Some("admin-set"),
        "the setting changed before the journal was durable"
    );
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        Some("1")
    );
    assert!(!controller.journal().is_empty());
}

#[test]
fn arming_or_locked_failure_ends_in_os_locked_never_unlocked() {
    for step in [
        ArmStep::Guard,
        ArmStep::Overlay,
        ArmStep::Hardening,
        ArmStep::Power,
    ] {
        let mut platform = FakePlatform::new();
        platform.fail_step(step);
        let mut controller = started(platform);
        controller.handle(Event::LockRequested {
            source: LockSource::Hotkey,
        });
        assert!(
            matches!(controller.state(), LockState::OsLocked { .. }),
            "{step:?} should stop in OsLocked, got {:?}",
            controller.state()
        );
        controller.handle(Event::OsLockConfirmed);
        assert!(
            matches!(
                controller.state(),
                LockState::OsLocked {
                    after_fail: Some(_)
                }
            ),
            "{step:?} should end in OsLocked"
        );
        assert!(
            !controller.returned_to_unlocked(),
            "{step:?} returned to Unlocked"
        );
    }

    let locked_failures = [
        (
            Event::AdvanceTime(HEARTBEAT_INTERVAL * HEARTBEAT_MISSES_BEFORE_FAILURE),
            FailReason::HeartbeatMissed,
        ),
        (Event::HostExited, FailReason::HostExited),
        (
            Event::Heartbeat(HeartbeatReport {
                seq: 1,
                guard: GuardHealth {
                    hook_alive: false,
                    last_physical_input_ms: None,
                },
                overlay: healthy_overlay(),
            }),
            FailReason::GuardUnhealthy,
        ),
        (
            Event::Heartbeat(HeartbeatReport {
                seq: 2,
                guard: healthy_guard(),
                overlay: OverlayHealth {
                    covered_monitors: 1,
                    capture_excluded: false,
                    topmost: true,
                },
            }),
            FailReason::OverlayUnhealthy,
        ),
    ];

    for (event, reason) in locked_failures {
        let mut controller = locked_started();
        controller.handle(event);
        assert!(
            controller.failure_events().contains(&reason),
            "missing {reason:?} in {:?}",
            controller.failure_events()
        );
        assert!(
            matches!(
                controller.state(),
                LockState::OsLocked {
                    after_fail: Some(failed)
                } if failed == &reason
            ),
            "got {:?}",
            controller.state()
        );
        controller.handle(Event::OsLockConfirmed);
        assert!(matches!(
            controller.state(),
            LockState::OsLocked {
                after_fail: Some(failed)
            } if failed == &reason
        ));
        assert!(!controller.returned_to_unlocked());
    }
}

#[test]
fn config_writes_are_rejected_outside_unlocked_with_the_session_not_os_locked() {
    let mut unlocked = started(FakePlatform::new());
    let revision = unlocked.config_revision();
    unlocked.handle(public(put_config(revision)));
    assert_eq!(unlocked.last_response(), Some(&ResponseKind::Applied));
    assert_eq!(unlocked.config_revision(), revision + 1);

    unlocked.handle(public(RequestKind::PutConfig {
        toml: String::new(),
        base_revision: unlocked.config_revision(),
    }));
    assert_eq!(
        unlocked.last_response(),
        Some(&ResponseKind::Invalid {
            errors: vec!["empty config".to_string()],
        })
    );

    unlocked.handle(public(put_config(0)));
    assert_eq!(unlocked.last_response(), Some(&ResponseKind::Conflict));

    unlocked.handle(Event::Public {
        role: Role::LockClient,
        kind: put_config(unlocked.config_revision()),
    });
    assert_eq!(unlocked.last_response(), Some(&ResponseKind::Unauthorized));

    let mut session_locked = started(FakePlatform::new());
    session_locked.handle(Event::Session(SessionEvent::OsLocked));
    assert!(matches!(session_locked.state(), LockState::Unlocked));
    assert!(session_locked.session_os_locked());
    reject_config(&mut session_locked);
    session_locked.handle(Event::Session(SessionEvent::OsUnlocked));
    assert!(!session_locked.session_os_locked());
    let revision = session_locked.config_revision();
    session_locked.handle(public(put_config(revision)));
    assert_eq!(session_locked.last_response(), Some(&ResponseKind::Applied));

    let mut arming = started(FakePlatform::new());
    arming.drive_manually();
    arming.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    assert!(matches!(arming.state(), LockState::Arming { .. }));
    reject_config(&mut arming);

    let mut locked = locked_started();
    reject_config(&mut locked);

    locked.drive_manually();
    verify(&mut locked);
    assert!(matches!(locked.state(), LockState::Unlocking { .. }));
    reject_config(&mut locked);

    let mut platform = FakePlatform::new();
    platform.fail_step(ArmStep::Guard);
    let mut failing = started(platform);
    failing.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    assert!(matches!(failing.state(), LockState::OsLocked { .. }));
    reject_config(&mut failing);
    failing.handle(Event::OsLockConfirmed);
    assert!(matches!(failing.state(), LockState::OsLocked { .. }));
    reject_config(&mut failing);

    let mut journal = Journal::empty();
    journal.record(JournalEntry {
        target: "DisableTaskMgr".to_string(),
        previous: Some("0".to_string()),
        new_value: "1".to_string(),
    });
    journal.mark_locked();
    let mut recovering = started(FakePlatform::new());
    recovering.drive_manually();
    recovering.handle(Event::ServiceStarted {
        journal,
        session_active: true,
    });
    assert!(matches!(recovering.state(), LockState::Recovering));
    reject_config(&mut recovering);
}

#[test]
fn unlocked_leaves_the_journal_empty_and_restores_pre_lock_settings() {
    let mut platform = FakePlatform::new();
    platform.set_setting(PolicySetting::DisableTaskMgr, "admin-set");
    platform.set_setting(PolicySetting::DisableLockWorkstation, "0");
    let mut controller = started(platform);
    controller.handle(Event::LockRequested {
        source: LockSource::LocalApi,
    });
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        Some("1")
    );
    assert!(!controller.journal().is_empty());

    verify(&mut controller);
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(controller.journal().is_empty());
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        Some("admin-set")
    );
    assert_eq!(
        controller
            .platform()
            .setting(PolicySetting::DisableLockWorkstation),
        Some("0")
    );

    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    controller.handle(Event::HostExited);
    controller.handle(Event::OsLockConfirmed);
    assert!(matches!(
        controller.state(),
        LockState::OsLocked {
            after_fail: Some(_)
        }
    ));
    controller.handle(Event::Session(SessionEvent::OsUnlocked));
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(controller.journal().is_empty());
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        Some("admin-set")
    );
    assert_eq!(
        controller
            .platform()
            .setting(PolicySetting::DisableLockWorkstation),
        Some("0")
    );
    assert!(
        controller
            .notifications()
            .iter()
            .any(|notice| notice.reason == FailReason::HostExited)
    );
}

#[test]
fn unlisted_transition_is_rejected_and_logged() {
    let mut controller = started(FakePlatform::new());
    controller.handle(Event::Verified {
        nonce: counter_nonce(1),
    });
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "Verified")
    );

    let mut controller = locked_started();
    controller.handle(Event::Session(SessionEvent::OsUnlocked));
    assert!(matches!(controller.state(), LockState::Locked { .. }));
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "OsUnlocked")
    );

    let mut controller = started(FakePlatform::new());
    controller.handle(Event::ServiceStopRequested);
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "ServiceStopRequested")
    );
}

#[test]
fn backoff_attempts_one_through_four_have_no_delay_then_double_from_thirty_seconds_to_fifteen_minutes_and_reset_on_success()
 {
    let mut controller = locked_started();
    for attempt in 1..=3 {
        controller.handle(Event::SubmitSecret {
            method: MethodId::softlock_pin(),
            secret: Secret::new("nope"),
        });
        assert_eq!(controller.failure_count(), attempt);
        assert_eq!(controller.backoff_delay(), Duration::ZERO);
        assert_eq!(controller.journal().failures(), attempt);
        assert!(!matches!(
            controller.state(),
            LockState::Locked {
                prompt: PromptState::Backoff { .. },
                ..
            }
        ));
    }

    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.failure_count(), 4);
    assert_eq!(
        controller.backoff_delay(),
        Duration::from_secs(30),
        "the 5th attempt waits 30s, so the delay starts after the 4th failure"
    );
    assert_eq!(controller.journal().failures(), 4);
    assert!(matches!(
        controller.state(),
        LockState::Locked {
            prompt: PromptState::Backoff { failures: 4, .. },
            ..
        }
    ));

    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(
        controller.failure_count(),
        4,
        "the 5th attempt is held for the delay"
    );

    advance_while_locked(
        &mut controller,
        Duration::from_secs(30) - Duration::from_millis(1),
    );
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.failure_count(), 4);
    controller.handle(Event::AdvanceTime(Duration::from_millis(1)));

    let schedule = [
        (5, 60u64),
        (6, 120),
        (7, 240),
        (8, 480),
        (9, 900),
        (10, 900),
    ];
    for (attempt, seconds) in schedule {
        controller.handle(Event::SubmitSecret {
            method: MethodId::softlock_pin(),
            secret: Secret::new("nope"),
        });
        assert_eq!(controller.failure_count(), attempt);
        assert_eq!(controller.backoff_delay(), Duration::from_secs(seconds));
        assert_eq!(controller.journal().failures(), attempt);
        advance_while_locked(&mut controller, Duration::from_secs(seconds));
    }

    let leaked = format!("{:?}", controller.rejection_log());
    assert!(!leaked.contains("nope"));

    verify(&mut controller);
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert_eq!(controller.failure_count(), 0);
    assert!(controller.journal().is_empty());

    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.failure_count(), 1);
    assert_eq!(controller.backoff_delay(), Duration::ZERO);
    assert_eq!(controller.journal().failures(), 1);
}

#[test]
fn three_missed_heartbeats_or_an_unhealthy_guard_or_overlay_emits_a_failure() {
    assert_eq!(HEARTBEAT_INTERVAL, Duration::from_millis(250));
    assert_eq!(HEARTBEAT_MISSES_BEFORE_FAILURE, 3);
    assert_eq!(ARM_STEP_TIMEOUT, Duration::from_secs(2));
    assert_eq!(SERVICE_SILENCE_LIMIT, Duration::from_secs(1));
    assert!(
        !softlock_core::lock_host_fails_closed_when_service_is_silent(Duration::from_millis(999))
    );
    assert!(softlock_core::lock_host_fails_closed_when_service_is_silent(SERVICE_SILENCE_LIMIT));

    let mut beating = locked_started();
    beating.handle(Event::AdvanceTime(HEARTBEAT_INTERVAL * 2));
    assert!(beating.failure_events().is_empty());
    beating.handle(Event::AdvanceTime(Duration::from_millis(249)));
    assert!(beating.failure_events().is_empty());
    beating.handle(Event::AdvanceTime(Duration::from_millis(1)));
    assert_eq!(beating.failure_events(), &[FailReason::HeartbeatMissed]);

    let mut reset = locked_started();
    reset.handle(Event::AdvanceTime(HEARTBEAT_INTERVAL * 2));
    reset.handle(Event::Heartbeat(HeartbeatReport {
        seq: 1,
        guard: healthy_guard(),
        overlay: healthy_overlay(),
    }));
    reset.handle(Event::AdvanceTime(HEARTBEAT_INTERVAL * 2));
    assert!(reset.failure_events().is_empty());
    reset.handle(Event::AdvanceTime(HEARTBEAT_INTERVAL));
    assert_eq!(reset.failure_events(), &[FailReason::HeartbeatMissed]);

    let mut controller = locked_started();
    controller.handle(Event::Heartbeat(HeartbeatReport {
        seq: 1,
        guard: GuardHealth {
            hook_alive: false,
            last_physical_input_ms: None,
        },
        overlay: healthy_overlay(),
    }));
    assert_eq!(controller.failure_events(), &[FailReason::GuardUnhealthy]);

    let mut controller = locked_started();
    controller.handle(Event::Heartbeat(HeartbeatReport {
        seq: 1,
        guard: healthy_guard(),
        overlay: OverlayHealth {
            covered_monitors: 0,
            capture_excluded: true,
            topmost: false,
        },
    }));
    assert_eq!(controller.failure_events(), &[FailReason::OverlayUnhealthy]);

    let mut idle = started(FakePlatform::new());
    idle.handle(Event::AdvanceTime(Duration::from_secs(5)));
    assert!(idle.failure_events().is_empty());

    let mut arming = started(FakePlatform::new());
    arming.drive_manually();
    arming.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    arming.handle(Event::AdvanceTime(
        ARM_STEP_TIMEOUT - Duration::from_millis(1),
    ));
    assert!(arming.failure_events().is_empty());
    arming.handle(Event::AdvanceTime(Duration::from_millis(1)));
    assert_eq!(arming.failure_events(), &[FailReason::ArmTimeout]);

    let mut stepped = started(FakePlatform::new());
    stepped.drive_manually();
    stepped.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    stepped.handle(Event::AdvanceTime(
        ARM_STEP_TIMEOUT - Duration::from_millis(1),
    ));
    assert!(stepped.failure_events().is_empty());
    stepped.finish_arm_step();
    assert!(matches!(
        stepped.state(),
        LockState::Arming {
            step: ArmStep::Guard,
            ..
        }
    ));
    stepped.handle(Event::AdvanceTime(
        ARM_STEP_TIMEOUT - Duration::from_millis(1),
    ));
    assert!(
        stepped.failure_events().is_empty(),
        "the 2s limit starts again on each arming step"
    );
    stepped.handle(Event::AdvanceTime(Duration::from_millis(1)));
    assert_eq!(stepped.failure_events(), &[FailReason::ArmTimeout]);

    let mut replay = locked_started();
    replay.handle(Event::Heartbeat(HeartbeatReport {
        seq: replay.next_heartbeat_seq(),
        guard: healthy_guard(),
        overlay: healthy_overlay(),
    }));
    replay.handle(Event::AdvanceTime(Duration::from_millis(200)));
    replay.handle(Event::Heartbeat(HeartbeatReport {
        seq: 1,
        guard: healthy_guard(),
        overlay: healthy_overlay(),
    }));
    replay.handle(Event::AdvanceTime(Duration::from_millis(600)));
    assert_eq!(
        replay.failure_events(),
        &[FailReason::HeartbeatMissed],
        "a replayed heartbeat must not refresh the watchdog"
    );

    let mut forged = locked_started();
    forged.handle(Event::Heartbeat(HeartbeatReport {
        seq: 1,
        guard: healthy_guard(),
        overlay: healthy_overlay(),
    }));
    forged.handle(Event::AdvanceTime(Duration::from_millis(200)));
    forged.handle(Event::Heartbeat(HeartbeatReport {
        seq: 99,
        guard: healthy_guard(),
        overlay: healthy_overlay(),
    }));
    forged.handle(Event::AdvanceTime(Duration::from_millis(600)));
    assert!(
        forged.failure_events().is_empty(),
        "a strictly later sequence is healthy"
    );

    let mut stale = locked_started();
    stale.handle(Event::Heartbeat(HeartbeatReport {
        seq: 5,
        guard: healthy_guard(),
        overlay: healthy_overlay(),
    }));
    stale.handle(Event::AdvanceTime(Duration::from_millis(200)));
    stale.handle(Event::Heartbeat(HeartbeatReport {
        seq: 4,
        guard: healthy_guard(),
        overlay: healthy_overlay(),
    }));
    stale.handle(Event::AdvanceTime(Duration::from_millis(600)));
    assert_eq!(
        stale.failure_events(),
        &[FailReason::HeartbeatMissed],
        "a stale heartbeat must not refresh the watchdog"
    );
}

#[test]
fn ipc_request_kinds_serialize_to_versioned_json_snapshots() {
    for (name, kind) in [
        (
            "request-hello",
            RequestKind::Hello {
                client_version: "0.1.0".to_string(),
            },
        ),
        ("request-get-status", RequestKind::GetStatus),
        (
            "request-lock",
            RequestKind::Lock {
                source: LockSource::Hotkey,
                note: Some("agent".to_string()),
            },
        ),
        ("request-hard-lock", RequestKind::HardLock),
        ("request-get-config", RequestKind::GetConfig),
        (
            "request-validate-config",
            RequestKind::ValidateConfig {
                toml: "schema_version = 1\n".to_string(),
            },
        ),
        (
            "request-put-config",
            RequestKind::PutConfig {
                toml: "schema_version = 1\n".to_string(),
                base_revision: 3,
            },
        ),
        (
            "request-confirm-sensitive-change",
            RequestKind::ConfirmSensitiveChange {
                token: Secret::new("token"),
            },
        ),
        (
            "request-set-softlock-pin",
            RequestKind::SetPin {
                pin: Secret::new("1234"),
            },
        ),
        ("request-clear-softlock-pin", RequestKind::ClearPin),
        ("request-subscribe", RequestKind::Subscribe),
        ("request-check-update", RequestKind::CheckUpdate),
        (
            "request-install-update",
            RequestKind::InstallUpdate {
                version: "0.2.0".to_string(),
                confirm_downgrade: false,
                manifest_json: None,
                manifest_sig: None,
                artifact_path: None,
                artifact_sig: None,
            },
        ),
    ] {
        let json = softlock_core::message_json(11, &kind).expect("request json");
        let value: serde_json::Value = serde_json::from_str(&json).expect("request json");
        assert_eq!(value["v"], 1, "{name} is missing the version field");
        assert_eq!(value["id"], 11);
        insta::assert_json_snapshot!(name, value);

        let frame = softlock_core::encode_frame(&json).expect("frame");
        let length = u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize;
        assert_eq!(length, json.len());
        assert_eq!(&frame[4..], json.as_bytes());
        let decoded = softlock_core::decode_request_frame(&frame).expect("round trip");
        assert_eq!(decoded.id, 11);
        assert_eq!(decoded.kind, kind);
    }
}

#[test]
fn ipc_response_kinds_serialize_to_versioned_json_snapshots() {
    let samples = [
        (
            "response-hello",
            ResponseKind::Hello {
                service_version: "0.1.0".to_string(),
                state: StateName::Unlocked,
                capabilities: vec!["lock".to_string()],
            },
        ),
        (
            "response-status",
            ResponseKind::Status {
                state: StateName::Locked,
                lock_source: Some(LockSource::Hotkey),
                guard: healthy_guard(),
                overlay: healthy_overlay(),
                last_fallback: None,
                service_version: None,
                last_self_check_utc_ms: None,
                disk_encryption: None,
                fail_closed_acknowledged: None,
            },
        ),
        ("response-accepted", ResponseKind::Accepted),
        ("response-already-locked", ResponseKind::AlreadyLocked),
        (
            "response-config",
            ResponseKind::Config {
                toml: "schema_version = 1\n".to_string(),
                revision: 4,
            },
        ),
        ("response-valid", ResponseKind::Valid),
        (
            "response-invalid",
            ResponseKind::Invalid {
                errors: vec!["empty config".to_string()],
            },
        ),
        ("response-applied", ResponseKind::Applied),
        (
            "response-needs-confirmation",
            ResponseKind::NeedsConfirmation {
                fields: vec!["unlock.methods".to_string()],
            },
        ),
        ("response-conflict", ResponseKind::Conflict),
        ("response-locked", ResponseKind::Locked),
        ("response-ok", ResponseKind::Ok),
        ("response-up-to-date", ResponseKind::UpToDate),
        (
            "response-available",
            ResponseKind::Available {
                version: "0.2.0".to_string(),
                notes: "notes".to_string(),
            },
        ),
        ("response-installing", ResponseKind::Installing),
        ("response-unsupported", ResponseKind::Unsupported),
        ("response-unauthorized", ResponseKind::Unauthorized),
        ("response-busy", ResponseKind::Busy),
        (
            "event-state-changed",
            ResponseKind::StateChanged {
                state: StateName::Locked,
            },
        ),
        (
            "event-config-changed",
            ResponseKind::ConfigChanged { revision: 4 },
        ),
        (
            "event-fell-back",
            ResponseKind::FellBackToOsLock {
                fallback: Fallback {
                    reason: FailReason::HeartbeatMissed,
                    at_ms: 750,
                    at_utc_ms: 1_763_635_620_000,
                },
            },
        ),
        (
            "event-update-available",
            ResponseKind::UpdateAvailable {
                version: "0.2.0".to_string(),
            },
        ),
    ];

    for (name, kind) in samples {
        let json = softlock_core::message_json(11, &kind).expect("response json");
        let value: serde_json::Value = serde_json::from_str(&json).expect("response json");
        assert_eq!(value["v"], 1, "{name} is missing the version field");
        assert_eq!(value["id"], 11);
        insta::assert_json_snapshot!(name, value);
    }
}

#[test]
fn ipc_unknown_major_version_is_rejected_as_unsupported() {
    for version in [0, 2, 99] {
        let json = format!(r#"{{"v":{version},"id":9,"kind":"Hello","client_version":"0.1.0"}}"#);
        let frame = softlock_core::encode_frame(&json).expect("frame");
        let error = softlock_core::decode_request_frame(&frame).expect_err("unknown major");
        assert_eq!(error, IpcError::Unsupported { id: 9 });
    }

    let unlock = softlock_core::encode_frame(r#"{"v":1,"id":4,"kind":"Unlock"}"#).expect("frame");
    assert_eq!(
        softlock_core::decode_request_frame(&unlock),
        Err(IpcError::Malformed)
    );
}

#[test]
fn unsupported_platform_message_matches_the_string_resource() {
    let value = common_json("crates/softlock-app/src/strings/platform.json");
    assert_eq!(value["unsupported"], UNSUPPORTED_PLATFORM_MESSAGE);
    assert_eq!(
        UnsupportedPlatform.capability_report().message,
        UNSUPPORTED_PLATFORM_MESSAGE
    );
    assert!(!UnsupportedPlatform.capability_report().is_supported());
}

fn common_json(relative: &str) -> serde_json::Value {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    serde_json::from_str(&text).expect("json")
}

#[test]
fn apply_before_journal_flush_fails_the_order_check() {
    let mut platform = FakePlatform::new();
    platform.set_setting(PolicySetting::DisableTaskMgr, "admin-set");
    let mut journal = Journal::empty();
    journal.record(JournalEntry {
        target: "DisableTaskMgr".to_string(),
        previous: Some("admin-set".to_string()),
        new_value: "1".to_string(),
    });
    let plan = HardeningPlan {
        changes: vec![PlannedChange {
            target: "DisableTaskMgr".to_string(),
            new_value: "1".to_string(),
        }],
    };
    platform.apply_settings_before_journal(&journal, &plan);
    assert!(
        !journal_is_durable_before_apply(platform.apply_events()),
        "applying before the flush must fail the order check: {:?}",
        platform.apply_events()
    );
}

#[test]
fn revert_failure_keeps_the_journal_and_does_not_unlock() {
    let mut unlocking = locked_started();
    unlocking.platform_mut().fail_revert(true);
    verify(&mut unlocking);
    assert!(matches!(
        unlocking.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::RevertFailed)
        }
    ));
    assert!(!unlocking.journal().is_empty());
    unlocking.handle(Event::OsLockConfirmed);
    assert!(matches!(
        unlocking.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::RevertFailed)
        }
    ));
    assert!(
        !unlocking.journal().is_empty(),
        "a failed revert on OS-lock confirmation keeps the journal"
    );
    assert!(!unlocking.returned_to_unlocked());

    let mut controller = locked_started();
    controller.platform_mut().fail_revert(true);
    controller.handle(Event::Session(SessionEvent::OsLocked));
    assert!(matches!(
        controller.state(),
        LockState::OsLocked { after_fail: None }
    ));
    assert!(!controller.journal().is_empty());
    controller.handle(Event::Session(SessionEvent::OsUnlocked));
    assert!(
        matches!(controller.state(), LockState::OsLocked { .. }),
        "a failed revert on sign-in must not reach Unlocked, state is {:?}",
        controller.state()
    );
    assert!(!controller.journal().is_empty());
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn flush_persists_failure_count_and_locked_flag_and_recovery_restores_backoff() {
    let mut journal = Journal::empty();
    journal.mark_locked();
    journal.set_failures(4);
    assert_eq!(journal.persisted().failures(), 0);
    assert!(!journal.persisted().says_locked());
    journal.flush();
    let saved = journal.persisted();
    assert_eq!(saved.failures(), 4);
    assert!(saved.says_locked());

    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut controller = started(platform);
    controller.handle(Event::ServiceStarted {
        journal: saved,
        session_active: true,
    });
    assert_eq!(controller.failure_count(), 4);
    assert_eq!(controller.journal().failures(), 4);
    assert_eq!(
        controller.backoff_delay(),
        Duration::from_secs(30),
        "a saved count of 4 is still the 30 s backoff after a restart"
    );
    let mut again = FakePlatform::new();
    again.fail_os_lock(true);
    let mut restarted = started(again);
    restarted.handle(Event::ServiceStarted {
        journal: controller.journal().persisted(),
        session_active: true,
    });
    assert_eq!(
        restarted.failure_count(),
        4,
        "restarting from the saved journal must keep the backoff count"
    );
    assert_eq!(restarted.backoff_delay(), Duration::from_secs(30));
    restarted.handle(Event::BackoffElapsed);
    assert_eq!(restarted.backoff_delay(), Duration::ZERO);
    assert_eq!(restarted.failure_count(), 4);
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed { .. }
    ));
    assert!(
        controller
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Recovering))
    );
}

#[test]
fn a_confirmed_os_lock_stays_locked_across_a_service_restart() {
    let mut journal = Journal::empty();
    journal.mark_os_held();
    let mut controller = started(FakePlatform::new());
    controller.handle(Event::ServiceStarted {
        journal,
        session_active: false,
    });
    assert!(matches!(controller.state(), LockState::OsLocked { .. }));
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn pin_and_password_failures_use_separate_counters() {
    let mut controller = locked_started();
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    controller.handle(Event::SubmitSecret {
        method: MethodId::os_password(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.failure_count(), 2);
    assert_eq!(controller.backoff_delay(), Duration::ZERO);
    assert!(matches!(controller.state(), LockState::Locked { .. }));
    let leaked = format!("{:?}", controller.rejection_log());
    assert!(!leaked.contains("nope"));

    let policy = softlock_core::LockoutPolicy {
        threshold: 10,
        window: Duration::from_secs(600),
    };
    assert_eq!(softlock_core::password_attempt_limit(10), Some(8));
    assert_eq!(softlock_core::password_attempt_limit(5), Some(3));
    assert_eq!(
        softlock_core::password_attempt_limit(softlock_core::unreadable_lockout_policy().threshold),
        Some(0),
        "an unreadable lockout policy allows no password attempt"
    );
    let now = softlock_core::ClockSample {
        tick: 1_000_000,
        wall_ms: 2_000_000,
    };
    let unread = softlock_core::password_gate(&[], softlock_core::unreadable_lockout_policy(), now);
    assert!(
        unread.exhausted && !unread.allow,
        "an unreadable policy must offer the PIN instead of a password attempt"
    );
    let stamp = softlock_core::PasswordStamp {
        tick: now.tick,
        wall_ms: now.wall_ms,
    };
    let waiting = softlock_core::password_gate(&[stamp], policy, now);
    assert!(!waiting.allow);
    assert_eq!(waiting.wait, Duration::from_secs(30));
    assert_eq!(controller.failure_count(), 2);
}

#[test]
fn windows_keeps_every_failure_until_the_latest_one_leaves_the_window() {
    // The same sequences a throwaway probe used. Aging failures out one by
    // one allowed a tenth logon with no 10-minute gap, and it allowed a
    // fifth logon at threshold 5 for both a 10-minute and a 30-minute window.
    let ten_minutes = softlock_core::LockoutPolicy {
        threshold: 10,
        window: Duration::from_secs(600),
    };
    let probed = [0u64, 30, 90, 210, 510, 630, 750, 870, 1110, 1230];
    assert!(
        password_attempts_allowed(ten_minutes, &probed) <= 8,
        "threshold 10 handed attempts back inside one observation window"
    );
    let five = softlock_core::LockoutPolicy {
        threshold: 5,
        window: Duration::from_secs(600),
    };
    assert!(password_attempts_allowed(five, &[0, 30, 90, 600, 660]) <= 3);
    let half_hour = softlock_core::LockoutPolicy {
        threshold: 5,
        window: Duration::from_secs(30 * 60),
    };
    assert!(password_attempts_allowed(half_hour, &[0, 30, 90, 1800, 1860]) <= 3);

    let stamps: Vec<softlock_core::PasswordStamp> = [0u64, 30, 90]
        .into_iter()
        .map(|secs| {
            let now = password_clock(secs);
            softlock_core::PasswordStamp {
                tick: now.tick,
                wall_ms: now.wall_ms,
            }
        })
        .collect();
    let oldest_aged = softlock_core::password_gate(&stamps, five, password_clock(600));
    assert_eq!(oldest_aged.active, 3);
    assert!(!oldest_aged.allow);
}

fn password_clock(secs: u64) -> softlock_core::ClockSample {
    softlock_core::ClockSample {
        tick: 10_000_000 + secs * 1000,
        wall_ms: 50_000_000 + secs * 1000,
    }
}

fn password_attempts_allowed(policy: softlock_core::LockoutPolicy, times: &[u64]) -> usize {
    let mut stamps = Vec::new();
    for secs in times {
        let now = password_clock(*secs);
        if softlock_core::password_gate(&stamps, policy, now).allow {
            stamps.push(softlock_core::PasswordStamp {
                tick: now.tick,
                wall_ms: now.wall_ms,
            });
        }
    }
    stamps.len()
}

#[test]
fn a_stamped_wait_is_what_a_restart_enforces() {
    let mut journal = Journal::empty();
    journal.mark_locked();
    journal.set_failures(4);
    journal.set_wait_ms(5_000);
    journal.flush();
    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut controller = started(platform);
    controller.handle(Event::ServiceStarted {
        journal: journal.persisted(),
        session_active: true,
    });
    assert_eq!(controller.backoff_delay(), Duration::from_secs(5));
    assert_eq!(controller.failure_count(), 4);
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed { .. }
    ));
}

#[test]
fn pin_and_confirmation_token_are_redacted_and_unsupported() {
    let pin = "1234";
    let token = "confirm-token";
    let set_pin = Event::Public {
        role: Role::App,
        kind: RequestKind::SetPin {
            pin: Secret::new(pin),
        },
    };
    assert_redacted(&format!("{set_pin:?}"), pin);
    let mut controller = started(FakePlatform::new());
    controller.handle(set_pin);
    assert_eq!(controller.last_response(), Some(&ResponseKind::Unsupported));
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "SetPin")
    );
    assert_redacted(&debug_output(&controller), pin);
    let confirm = Event::Public {
        role: Role::App,
        kind: RequestKind::ConfirmSensitiveChange {
            token: Secret::new(token),
        },
    };
    assert_redacted(&format!("{confirm:?}"), token);
    controller.handle(confirm);
    assert_eq!(controller.last_response(), Some(&ResponseKind::Unsupported));
    assert_redacted(&debug_output(&controller), token);
    assert_redacted(&debug_output(&controller), pin);
    controller.handle(public(RequestKind::ClearPin));
    assert_eq!(controller.last_response(), Some(&ResponseKind::Unsupported));
    controller.handle(public(RequestKind::CheckUpdate));
    assert_eq!(controller.last_response(), Some(&ResponseKind::Unsupported));
    controller.handle(public(RequestKind::InstallUpdate {
        version: "0.2.0".to_string(),
        confirm_downgrade: false,
        manifest_json: None,
        manifest_sig: None,
        artifact_path: None,
        artifact_sig: None,
    }));
    assert_eq!(controller.last_response(), Some(&ResponseKind::Unsupported));
}

#[test]
fn submit_secret_without_a_verified_verdict_does_not_unlock() {
    let mut controller = locked_started();
    controller.platform_mut().accept_secrets(true);
    assert!(controller.platform().secrets_flag());
    controller.platform_mut().fail_revert(true);
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("ok"),
    });
    assert!(matches!(controller.state(), LockState::Locked { .. }));
    assert!(
        !controller
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Unlocking { .. }))
    );

    let mut verified = locked_started();
    verified
        .platform_mut()
        .set_secret_verdict(Verdict::Verified);
    verified.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("ok"),
    });
    assert!(
        verified
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Unlocking { .. }))
    );
    assert!(matches!(verified.state(), LockState::Unlocked));
}

#[test]
fn service_stop_during_arming_fails_closed() {
    let mut controller = started(FakePlatform::new());
    controller.drive_manually();
    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    assert!(matches!(controller.state(), LockState::Arming { .. }));
    controller.handle(Event::ServiceStopRequested);
    assert!(matches!(
        controller.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::ServiceStop)
        }
    ));
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn prompt_events_do_not_clear_the_backoff_deadline() {
    let mut controller = locked_started();
    for _ in 0..4 {
        controller.handle(Event::SubmitSecret {
            method: MethodId::softlock_pin(),
            secret: Secret::new("nope"),
        });
    }
    assert!(!controller.backoff_delay().is_zero());
    let count = controller.failure_count();
    controller.handle(Event::PromptOpened {
        method: MethodId::windows_hello(),
    });
    controller.handle(Event::PassthroughStarted {
        method: MethodId::windows_hello(),
    });
    controller.handle(Event::VerificationStarted {
        method: MethodId::softlock_pin(),
    });
    assert!(!controller.backoff_delay().is_zero());
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.failure_count(), count);
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "SubmitSecret")
    );
    assert!(matches!(controller.state(), LockState::Locked { .. }));
}

#[test]
fn failing_closed_counts_wrong_secrets_and_applies_backoff() {
    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut controller = started(platform);
    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    controller.handle(Event::HostExited);
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));

    for attempt in 1..=3 {
        controller.handle(Event::SubmitSecret {
            method: MethodId::softlock_pin(),
            secret: Secret::new("nope"),
        });
        assert_eq!(controller.failure_count(), attempt);
        assert_eq!(controller.backoff_delay(), Duration::ZERO);
        assert_eq!(controller.journal().failures(), attempt);
        assert!(matches!(
            controller.state(),
            LockState::FailingClosed {
                reason: FailReason::HostExited
            }
        ));
    }

    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.failure_count(), 4);
    assert_eq!(controller.backoff_delay(), Duration::from_secs(30));
    assert_eq!(controller.journal().failures(), 4);
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));

    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(
        controller.failure_count(),
        4,
        "the 5th attempt is held for the delay"
    );
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "SubmitSecret")
    );

    controller.handle(Event::AdvanceTime(Duration::from_secs(30)));
    assert_eq!(controller.backoff_delay(), Duration::ZERO);
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.failure_count(), 5);
    assert_eq!(controller.backoff_delay(), Duration::from_secs(60));
}

#[test]
fn failing_closed_unlocks_only_through_a_matching_nonce() {
    let mut available = locked_started();
    available.handle(Event::HostExited);
    assert!(!available.os_lock_unavailable());
    available.handle(Event::RequestHello);
    assert!(available.broker_nonce().is_none());
    available.handle(Event::Verified {
        nonce: counter_nonce(1),
    });
    assert!(
        matches!(available.state(), LockState::OsLocked { .. }),
        "a nonce unlock ran while the OS lock was still available: {:?}",
        available.state()
    );

    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut controller = started(platform);
    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    controller.handle(Event::HostExited);
    assert!(controller.os_lock_unavailable());
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed { .. }
    ));

    controller.handle(Event::Verified {
        nonce: counter_nonce(1),
    });
    assert!(
        matches!(controller.state(), LockState::FailingClosed { .. }),
        "a missing nonce left FailingClosed"
    );

    controller.handle(Event::RequestHello);
    let nonce = controller.broker_nonce().expect("broker nonce");
    controller.handle(Event::Verified {
        nonce: counter_nonce(9),
    });
    assert!(
        matches!(controller.state(), LockState::FailingClosed { .. }),
        "a bad nonce left FailingClosed"
    );

    controller.handle(Event::Verified { nonce });
    assert!(
        controller
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Unlocking { .. })),
        "a matching nonce did not pass through Unlocking"
    );
    assert!(
        matches!(controller.state(), LockState::Unlocked),
        "a matching nonce did not unlock"
    );
}

#[test]
fn note_failure_flushes_the_failure_count() {
    let mut controller = locked_started();
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("nope"),
    });
    assert_eq!(controller.journal().persisted().failures(), 1);
    let before = controller.visited().len();
    controller.handle(Event::SubmitSecret {
        method: MethodId::softlock_pin(),
        secret: Secret::new("again"),
    });
    assert!(controller.visited().len() > before);
    assert_eq!(controller.journal().persisted().failures(), 2);
}

#[test]
fn backend_instance_ids_stay_in_the_controller_journal() {
    let mut controller = locked_started();
    assert!(
        controller
            .journal()
            .entries()
            .iter()
            .any(|entry| entry.target == FakePlatform::DEVICE_INSTANCE),
        "backend journal writes were dropped: {:?}",
        controller.journal().entries()
    );
    assert_eq!(
        controller.platform().extra(FakePlatform::DEVICE_INSTANCE),
        Some("blocked")
    );
    verify(&mut controller);
    assert!(controller.journal().is_empty());
    assert_eq!(
        controller.platform().extra(FakePlatform::DEVICE_INSTANCE),
        None
    );
}

#[test]
fn hard_lock_while_locked_is_rejected_from_the_app_and_other_public_roles() {
    for role in [Role::App, Role::LockClient, Role::Broker] {
        let mut controller = locked_started();
        controller.handle(Event::Public {
            role,
            kind: RequestKind::HardLock,
        });
        assert_eq!(
            controller.last_response(),
            Some(&ResponseKind::Unauthorized)
        );
        assert!(
            controller
                .rejection_log()
                .iter()
                .any(|rejection| rejection.event == "HardLock"),
            "{role:?} was not logged"
        );
        assert!(matches!(controller.state(), LockState::Locked { .. }));
    }
}

#[test]
fn each_overlay_health_field_fails_closed() {
    let broken = [
        OverlayHealth {
            covered_monitors: 0,
            capture_excluded: true,
            topmost: true,
        },
        OverlayHealth {
            covered_monitors: 1,
            capture_excluded: false,
            topmost: true,
        },
        OverlayHealth {
            covered_monitors: 1,
            capture_excluded: true,
            topmost: false,
        },
    ];
    for overlay in broken {
        let mut controller = locked_started();
        controller.handle(Event::Heartbeat(HeartbeatReport {
            seq: 1,
            guard: healthy_guard(),
            overlay,
        }));
        assert_eq!(controller.failure_events(), &[FailReason::OverlayUnhealthy]);
    }
}

#[test]
fn revert_failure_on_os_lock_confirmation_keeps_the_original_reason() {
    let mut controller = locked_started();
    controller.platform_mut().fail_revert(true);
    controller.handle(Event::HostExited);
    controller.handle(Event::OsLockConfirmed);
    assert!(matches!(
        controller.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::HostExited)
        }
    ));
    assert!(!controller.journal().is_empty());
    assert!(controller.platform().guard_is_armed());
}

#[test]
fn failed_revert_after_sign_in_disarms_and_asks_for_repair() {
    let mut controller = locked_started();
    controller.platform_mut().fail_revert(true);
    controller.handle(Event::HostExited);
    controller.handle(Event::OsLockConfirmed);
    controller.handle(Event::Session(SessionEvent::OsUnlocked));
    assert!(matches!(controller.state(), LockState::OsLocked { .. }));
    assert!(!controller.journal().is_empty());
    assert!(!controller.returned_to_unlocked());
    assert!(!controller.platform().guard_is_armed());
    assert!(!controller.platform().overlay_is_shown());
    assert!(
        controller
            .notifications()
            .iter()
            .any(|notice| notice.reason == FailReason::Repair)
    );
}

#[test]
fn a_sign_in_repair_lets_the_next_lock_start_and_unlock() {
    let mut controller = locked_started();
    controller.handle(Event::HostExited);
    controller.handle(Event::OsLockConfirmed);
    assert!(
        matches!(controller.state(), LockState::OsLocked { .. }),
        "the disconnect did not confirm"
    );
    // The service has run repair_leftover. This is the state half of that route.
    controller.release_after_repair();
    assert!(
        matches!(controller.state(), LockState::Unlocked),
        "repair left {:?}",
        controller.state()
    );
    controller.handle(Event::LockRequested {
        source: LockSource::App,
    });
    assert!(
        matches!(controller.state(), LockState::Locked { .. }),
        "the next lock did not start: {:?}",
        controller.state()
    );
    verify(&mut controller);
    assert!(
        matches!(controller.state(), LockState::Unlocked),
        "the next lock did not unlock: {:?}",
        controller.state()
    );
}

#[test]
fn os_lock_uses_the_console_session_and_its_result() {
    let mut platform = FakePlatform::new();
    platform.set_console_session(SessionId::from_raw(7));
    let mut controller = started(platform);
    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    controller.handle(Event::HostExited);
    assert_eq!(
        controller.platform().last_os_lock_session(),
        Some(SessionId::from_raw(7))
    );

    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut controller = started(platform);
    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    controller.handle(Event::HostExited);
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "OsLock")
    );
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));
}

#[test]
fn sensitive_config_needs_confirmation_and_is_not_applied() {
    let cases = [
        ("[unlock]\nmethods = []\n", vec!["unlock".to_string()]),
        ("unlock.methods = []\n", vec!["unlock".to_string()]),
        ("unlock = { methods = [] }\n", vec!["unlock".to_string()]),
        ("[unlock.pin]\n", vec!["unlock".to_string()]),
        ("[ unlock ]\n", vec!["unlock".to_string()]),
        ("takeover.win_l = true\n", vec!["takeover".to_string()]),
    ];
    for (toml, fields) in cases {
        let mut controller = started(FakePlatform::new());
        let revision = controller.config_revision();
        let before = controller.config_toml().to_string();
        controller.handle(public(RequestKind::PutConfig {
            toml: toml.to_string(),
            base_revision: revision,
        }));
        assert_eq!(
            controller.last_response(),
            Some(&ResponseKind::NeedsConfirmation { fields }),
            "{toml:?} was applied or named the wrong tables"
        );
        assert_eq!(controller.config_revision(), revision, "{toml:?}");
        assert_eq!(controller.config_toml(), before, "{toml:?}");
    }

    let mut controller = started(FakePlatform::new());
    let revision = controller.config_revision();
    let before = controller.config_toml().to_string();
    controller.handle(public(RequestKind::PutConfig {
        toml: "unlock = [\n".to_string(),
        base_revision: revision,
    }));
    assert_eq!(
        controller.last_response(),
        Some(&ResponseKind::NeedsConfirmation {
            fields: vec![
                "unlock".to_string(),
                "hardening".to_string(),
                "takeover".to_string(),
            ],
        }),
        "a document that does not parse must not be applied"
    );
    assert_eq!(controller.config_revision(), revision);
    assert_eq!(controller.config_toml(), before);
}

#[test]
fn unchanged_sensitive_tables_do_not_block_non_sensitive_updates() {
    let mut controller = started(FakePlatform::new());
    let base = concat!(
        "schema_version = 1\n\n",
        "[unlock]\n",
        "methods = [\"hello\", \"pin\"]\n\n",
        "[takeover]\n",
        "idle_lock = true\n",
        "lid_close = true\n\n",
        "[updates]\n",
        "channel = \"stable\"\n",
        "auto_check = true\n",
    );
    let rev1 = controller.config_revision();
    assert_eq!(
        controller.apply_confirmed_config(base.to_string(), rev1),
        ResponseKind::Applied
    );
    let rev2 = controller.config_revision();

    // Changing only [updates] while keeping [unlock] and [takeover] identical must apply immediately.
    let dev_updates = base.replace("channel = \"stable\"", "channel = \"dev\"");
    controller.handle(public(RequestKind::PutConfig {
        toml: dev_updates.clone(),
        base_revision: rev2,
    }));
    assert_eq!(controller.last_response(), Some(&ResponseKind::Applied));
    let rev3 = controller.config_revision();
    assert_eq!(rev3, rev2 + 1);

    // Modifying [takeover] must still require confirmation.
    let changed_takeover = dev_updates.replace("idle_lock = true", "idle_lock = false");
    controller.handle(public(RequestKind::PutConfig {
        toml: changed_takeover,
        base_revision: rev3,
    }));
    assert_eq!(
        controller.last_response(),
        Some(&ResponseKind::NeedsConfirmation {
            fields: vec!["takeover".to_string()],
        })
    );
    assert_eq!(controller.config_revision(), rev3);

    // Removing [takeover] must also require confirmation.
    let removed_takeover = concat!(
        "schema_version = 1\n\n",
        "[unlock]\n",
        "methods = [\"hello\", \"pin\"]\n\n",
        "[updates]\n",
        "channel = \"dev\"\n",
        "auto_check = true\n",
    );
    controller.handle(public(RequestKind::PutConfig {
        toml: removed_takeover.to_string(),
        base_revision: rev3,
    }));
    assert_eq!(
        controller.last_response(),
        Some(&ResponseKind::NeedsConfirmation {
            fields: vec!["takeover".to_string()],
        })
    );
    assert_eq!(controller.config_revision(), rev3);
}

#[test]
fn failure_events_and_notifications_stay_within_the_ring() {
    let mut controller = started(FakePlatform::new());
    for _ in 0..80 {
        controller.handle(Event::LockRequested {
            source: LockSource::Hotkey,
        });
        controller.handle(Event::HostExited);
        controller.handle(Event::OsLockConfirmed);
        controller.handle(Event::Session(SessionEvent::OsUnlocked));
    }
    assert_eq!(controller.failure_events().len(), 64);
    assert_eq!(controller.notifications().len(), 64);
}

#[test]
fn hard_lock_from_the_app_while_locked_is_rejected() {
    let mut controller = locked_started();
    let attempts = controller.os_lock_attempts();
    controller.handle(Event::Public {
        role: Role::App,
        kind: RequestKind::HardLock,
    });
    assert_eq!(
        controller.last_response(),
        Some(&ResponseKind::Unauthorized)
    );
    assert!(matches!(controller.state(), LockState::Locked { .. }));
    assert_eq!(controller.os_lock_attempts(), attempts);
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn hard_lock_from_the_lock_host_while_locked_fails_closed() {
    let mut controller = locked_started();
    controller.handle(Event::Public {
        role: Role::LockHost,
        kind: RequestKind::HardLock,
    });
    assert!(matches!(
        controller.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::HardLock)
        }
    ));
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn note_os_lock_held_clears_only_failing_closed_os_locked_or_unlocked() {
    let mut locked = locked_started();
    locked.test_mark_os_lock_down();
    assert!(locked.os_lock_unavailable());
    assert!(locked.recovery_due());
    locked.note_os_lock_held();
    assert!(
        locked.os_lock_unavailable(),
        "a guarded lock dropped the OS-lock failure"
    );
    assert!(locked.recovery_due());
    assert!(matches!(locked.state(), LockState::Locked { .. }));

    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut failing = started(platform);
    failing.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    failing.handle(Event::HostExited);
    assert!(matches!(failing.state(), LockState::FailingClosed { .. }));
    assert!(failing.os_lock_unavailable());
    assert!(failing.recovery_due());
    failing.note_os_lock_held();
    assert!(!failing.os_lock_unavailable());
    assert!(!failing.recovery_due());
    assert!(matches!(failing.state(), LockState::FailingClosed { .. }));

    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut unlocked = started(platform);
    unlocked.handle(Event::Public {
        role: Role::App,
        kind: RequestKind::HardLock,
    });
    assert!(matches!(unlocked.state(), LockState::Unlocked));
    assert!(unlocked.os_lock_unavailable());
    unlocked.note_os_lock_held();
    assert!(!unlocked.os_lock_unavailable());
    assert!(matches!(unlocked.state(), LockState::Unlocked));
}

#[test]
fn hard_lock_from_the_app_while_unlocked_calls_the_os_lock_and_stays_unlocked() {
    let mut controller = started(FakePlatform::new());
    controller.handle(Event::Public {
        role: Role::App,
        kind: RequestKind::HardLock,
    });
    assert_eq!(controller.last_response(), Some(&ResponseKind::Accepted));
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(controller.os_lock_attempts() >= 1);
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn length_prefix_above_64_kib_is_rejected_before_allocation() {
    let over = ((MAX_FRAME as u32) + 1).to_le_bytes();
    assert_eq!(checked_body_len(&over), Err(IpcError::Malformed));
    assert_eq!(
        checked_body_len(&u32::MAX.to_le_bytes()),
        Err(IpcError::Malformed)
    );
    assert_eq!(checked_body_len(&32u32.to_le_bytes()).expect("fits"), 32);
}

#[test]
fn ipc_rejects_an_oversized_length_prefix() {
    let mut declared = ((MAX_FRAME as u32) + 1).to_le_bytes().to_vec();
    declared.extend_from_slice(&[b'{'; 8]);
    assert_eq!(
        softlock_core::decode_request_frame(&declared),
        Err(IpcError::Malformed)
    );
    assert_eq!(
        softlock_core::decode_request_frame(&u32::MAX.to_le_bytes()),
        Err(IpcError::Malformed)
    );
    let oversized = "x".repeat(MAX_FRAME + 1);
    assert!(softlock_core::encode_frame(&oversized).is_err());
}

#[test]
fn ipc_unknown_fields_are_rejected() {
    let frame = softlock_core::encode_frame(r#"{"v":1,"id":3,"kind":"GetStatus","extra":true}"#)
        .expect("frame");
    assert_eq!(
        softlock_core::decode_request_frame(&frame),
        Err(IpcError::Malformed)
    );
}

#[test]
fn pin_wire_kind_is_fixed() {
    let json = softlock_core::message_json(
        1,
        &RequestKind::SetPin {
            pin: Secret::new("1234"),
        },
    )
    .expect("json");
    let value: serde_json::Value = serde_json::from_str(&json).expect("json");
    assert_eq!(value["kind"], "SetPin");
    let cleared = softlock_core::message_json(1, &RequestKind::ClearPin).expect("json");
    let cleared: serde_json::Value = serde_json::from_str(&cleared).expect("json");
    assert_eq!(cleared["kind"], "ClearPin");
}

#[test]
fn trace_and_rejections_stay_within_the_ring() {
    let mut controller = started(FakePlatform::new());
    for _ in 0..80 {
        controller.handle(Event::Verified {
            nonce: counter_nonce(1),
        });
    }
    assert_eq!(controller.rejection_log().len(), 64);
    assert!(controller.visited().len() <= 64);
}

proptest! {
    #[test]
    fn ipc_decoder_does_not_panic_on_arbitrary_bytes(
        bytes in proptest::collection::vec(any::<u8>(), 0..256)
    ) {
        let _ = softlock_core::decode_request_frame(&bytes);
    }

    #[test]
    fn ipc_decoder_rejects_every_oversized_prefix(
        length in ((MAX_FRAME as u32) + 1)..=u32::MAX
    ) {
        prop_assert_eq!(
            softlock_core::decode_request_frame(&length.to_le_bytes()),
            Err(IpcError::Malformed)
        );
    }
}

#[test]
fn service_stop_requested_while_locked_fails_closed() {
    let mut controller = locked_started();
    controller.handle(Event::ServiceStopRequested);
    assert!(matches!(
        controller.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::ServiceStop)
        }
    ));
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn recovering_with_no_active_lock_reverts_the_journal_and_unlocks() {
    let mut platform = FakePlatform::new();
    platform.set_setting(PolicySetting::DisableTaskMgr, "1");
    let mut journal = Journal::empty();
    journal.record(JournalEntry {
        target: "DisableTaskMgr".to_string(),
        previous: Some("0".to_string()),
        new_value: "1".to_string(),
    });
    journal.mark_locked();
    journal.flush();
    let mut controller = started(platform);
    controller.handle(Event::ServiceStarted {
        journal,
        session_active: false,
    });
    assert!(
        controller
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Recovering))
    );
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(controller.journal().is_empty());
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        Some("0")
    );
}

#[test]
fn a_registry_change_reasserts_without_waiting() {
    let mut controller = locked_started();
    controller
        .platform_mut()
        .clear_policy(PolicySetting::DisableTaskMgr);
    controller.handle(Event::PolicyChanged);
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        Some("1")
    );
    assert!(matches!(controller.state(), LockState::Locked { .. }));
}

#[test]
fn repair_while_locked_does_not_revert_or_unlock() {
    let mut controller = locked_started();
    let locked = controller
        .platform()
        .setting(PolicySetting::DisableTaskMgr)
        .map(str::to_string);
    controller.handle(Event::Repair);
    assert!(matches!(controller.state(), LockState::Locked { .. }));
    assert_eq!(
        controller
            .platform()
            .setting(PolicySetting::DisableTaskMgr)
            .map(str::to_string),
        locked
    );
    assert!(!controller.journal().is_empty());
    assert!(!controller.returned_to_unlocked());
}

#[test]
fn a_reassert_failure_is_not_unlocked() {
    let mut controller = locked_started();
    controller.platform_mut().fail_reassert(true);
    controller.handle(Event::ReassertFailed);
    assert!(!controller.returned_to_unlocked());
    assert!(matches!(
        controller.state(),
        LockState::OsLocked { .. } | LockState::FailingClosed { .. }
    ));
}

#[test]
fn unlock_restores_absent_zero_and_administrator_one() {
    for previous in [None, Some("0"), Some("1")] {
        let mut platform = FakePlatform::new();
        if let Some(value) = previous {
            platform.set_setting(PolicySetting::DisableTaskMgr, value);
        }
        let mut controller = started(platform);
        controller.handle(Event::LockRequested {
            source: LockSource::App,
        });
        assert_eq!(
            controller.platform().setting(PolicySetting::DisableTaskMgr),
            Some("1")
        );
        let nonce = LaunchNonce::from_bytes([7; 32]);
        controller.handle(Event::AdoptLaunchNonce {
            nonce: nonce.clone(),
        });
        controller.handle(Event::Verified { nonce });
        assert!(matches!(controller.state(), LockState::Unlocked));
        assert_eq!(
            controller.platform().setting(PolicySetting::DisableTaskMgr),
            previous
        );
        assert!(controller.journal().is_empty());
        controller.handle(Event::Repair);
        assert_eq!(
            controller.platform().setting(PolicySetting::DisableTaskMgr),
            previous
        );
    }
}

#[test]
fn an_external_clear_is_reasserted_at_five_seconds_and_not_before() {
    let mut controller = locked_started();
    controller
        .platform_mut()
        .clear_policy(PolicySetting::DisableTaskMgr);
    advance_while_locked(&mut controller, Duration::from_millis(4_999));
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        None,
        "Task Manager must stay cleared until 5 s"
    );
    advance_while_locked(&mut controller, Duration::from_millis(1));
    assert_eq!(
        controller.platform().setting(PolicySetting::DisableTaskMgr),
        Some("1"),
        "Task Manager must be re-asserted at 5 s"
    );
    assert!(matches!(controller.state(), LockState::Locked { .. }));
}

#[test]
fn recovering_with_an_active_session_fails_closed() {
    let mut journal = Journal::empty();
    journal.record(JournalEntry {
        target: "DisableTaskMgr".to_string(),
        previous: Some("0".to_string()),
        new_value: "1".to_string(),
    });
    journal.mark_locked();
    journal.flush();
    let mut controller = started(FakePlatform::new());
    controller.handle(Event::ServiceStarted {
        journal,
        session_active: true,
    });
    assert!(
        controller
            .visited()
            .iter()
            .any(|state| matches!(state, LockState::Recovering))
    );
    assert!(matches!(
        controller.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::SessionActive)
        }
    ));
    assert!(
        controller.journal().is_empty(),
        "a confirmed OS lock reverts the journal"
    );
    assert!(!controller.returned_to_unlocked());
}

/// Request the property test can clone while it shrinks. The PIN and token
/// stay plain strings until the step runs, so shrinking does not clone a `Secret`.
#[derive(Clone, Debug)]
enum GeneratedRequest {
    Hello {
        client_version: String,
    },
    GetStatus,
    Lock {
        source: LockSource,
        note: Option<String>,
    },
    HardLock,
    GetConfig,
    ValidateConfig {
        toml: String,
    },
    PutConfig {
        toml: String,
        base_revision: u64,
    },
    ConfirmSensitiveChange {
        token: String,
    },
    SetPin {
        pin: String,
    },
    ClearPin,
    Subscribe,
    CheckUpdate,
    InstallUpdate {
        version: String,
    },
}

impl GeneratedRequest {
    fn into_kind(self) -> RequestKind {
        match self {
            Self::Hello { client_version } => RequestKind::Hello { client_version },
            Self::GetStatus => RequestKind::GetStatus,
            Self::Lock { source, note } => RequestKind::Lock { source, note },
            Self::HardLock => RequestKind::HardLock,
            Self::GetConfig => RequestKind::GetConfig,
            Self::ValidateConfig { toml } => RequestKind::ValidateConfig { toml },
            Self::PutConfig {
                toml,
                base_revision,
            } => RequestKind::PutConfig {
                toml,
                base_revision,
            },
            Self::ConfirmSensitiveChange { token } => RequestKind::ConfirmSensitiveChange {
                token: Secret::new(token),
            },
            Self::SetPin { pin } => RequestKind::SetPin {
                pin: Secret::new(pin),
            },
            Self::ClearPin => RequestKind::ClearPin,
            Self::Subscribe => RequestKind::Subscribe,
            Self::CheckUpdate => RequestKind::CheckUpdate,
            Self::InstallUpdate { version } => RequestKind::InstallUpdate {
                version,
                confirm_downgrade: false,
                manifest_json: None,
                manifest_sig: None,
                artifact_path: None,
                artifact_sig: None,
            },
        }
    }
}

fn arb_request() -> impl Strategy<Value = GeneratedRequest> {
    prop_oneof![
        string_regex("[a-z0-9.]{1,8}")
            .unwrap()
            .prop_map(|client_version| { GeneratedRequest::Hello { client_version } }),
        Just(GeneratedRequest::GetStatus),
        (
            prop_oneof![
                Just(LockSource::Hotkey),
                Just(LockSource::Tray),
                Just(LockSource::App),
                Just(LockSource::LocalApi),
            ],
            prop::option::of(string_regex("[a-z]{0,12}").unwrap()),
        )
            .prop_map(|(source, note)| GeneratedRequest::Lock { source, note }),
        Just(GeneratedRequest::HardLock),
        Just(GeneratedRequest::GetConfig),
        string_regex("[a-z0-9]{0,16}")
            .unwrap()
            .prop_map(|toml| { GeneratedRequest::ValidateConfig { toml } }),
        (
            string_regex("[a-z0-9]{0,16}").unwrap(),
            any::<u8>().prop_map(u64::from),
        )
            .prop_map(|(toml, base_revision)| GeneratedRequest::PutConfig {
                toml,
                base_revision,
            }),
        string_regex("[a-z0-9]{0,8}")
            .unwrap()
            .prop_map(|token| { GeneratedRequest::ConfirmSensitiveChange { token } }),
        string_regex("[0-9]{4}")
            .unwrap()
            .prop_map(|pin| GeneratedRequest::SetPin { pin }),
        Just(GeneratedRequest::ClearPin),
        Just(GeneratedRequest::Subscribe),
        Just(GeneratedRequest::CheckUpdate),
        string_regex("[0-9.]{1,8}")
            .unwrap()
            .prop_map(|version| { GeneratedRequest::InstallUpdate { version } }),
    ]
}

#[derive(Clone, Debug)]
enum Start {
    Unlocked,
    Arming,
    LockedIdle,
    LockedOpen,
    LockedPassthrough,
    LockedVerifying,
    LockedBackoff,
    Unlocking,
    FailingClosed,
    OsLocked,
    Recovering,
}

#[derive(Clone, Debug)]
enum Step {
    Public {
        role: Role,
        request: GeneratedRequest,
    },
    Session(SessionEvent),
    VerifiedBroker,
    VerifiedStale,
    VerifiedCounter,
    PromptThenSubmit,
    SubmitSecret,
    HostExited,
    Advance,
    HeartbeatFresh,
    HeartbeatReplay,
    HeartbeatForged,
    RequestHello,
    ServiceStop,
    PromptOpened,
}

fn reach(start: Start) -> LockController<FakePlatform> {
    match start {
        Start::Unlocked => started(FakePlatform::new()),
        Start::Arming => {
            let mut controller = started(FakePlatform::new());
            controller.drive_manually();
            controller.handle(Event::LockRequested {
                source: LockSource::Hotkey,
            });
            controller
        }
        Start::LockedIdle => locked_started(),
        Start::LockedOpen => {
            let mut controller = locked_started();
            controller.handle(Event::PromptOpened {
                method: MethodId::windows_hello(),
            });
            controller
        }
        Start::LockedPassthrough => {
            let mut controller = locked_started();
            controller.handle(Event::PassthroughStarted {
                method: MethodId::windows_hello(),
            });
            controller
        }
        Start::LockedVerifying => {
            let mut controller = locked_started();
            controller.handle(Event::VerificationStarted {
                method: MethodId::softlock_pin(),
            });
            controller
        }
        Start::LockedBackoff => {
            let mut controller = locked_started();
            for _ in 0..4 {
                controller.handle(Event::SubmitSecret {
                    method: MethodId::softlock_pin(),
                    secret: Secret::new("nope"),
                });
            }
            controller
        }
        Start::Unlocking => {
            let mut controller = locked_started();
            controller.drive_manually();
            verify(&mut controller);
            controller
        }
        Start::FailingClosed => {
            let mut controller = locked_started();
            controller.handle(Event::HostExited);
            controller
        }
        Start::OsLocked => {
            let mut controller = locked_started();
            controller.handle(Event::HostExited);
            controller.handle(Event::OsLockConfirmed);
            controller
        }
        Start::Recovering => {
            let mut journal = Journal::empty();
            journal.mark_locked();
            journal.flush();
            let mut controller = started(FakePlatform::new());
            controller.drive_manually();
            controller.handle(Event::ServiceStarted {
                journal,
                session_active: true,
            });
            controller
        }
    }
}

fn arb_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (
            prop_oneof![
                Just(Role::App),
                Just(Role::LockClient),
                Just(Role::LockHost),
                Just(Role::Broker),
            ],
            arb_request(),
        )
            .prop_map(|(role, request)| Step::Public { role, request }),
        prop_oneof![
            Just(SessionEvent::OsLocked),
            Just(SessionEvent::OsUnlocked),
            Just(SessionEvent::Logon),
            Just(SessionEvent::Logoff),
        ]
        .prop_map(Step::Session),
        Just(Step::VerifiedBroker),
        Just(Step::VerifiedStale),
        Just(Step::VerifiedCounter),
        Just(Step::PromptThenSubmit),
        Just(Step::SubmitSecret),
        Just(Step::HostExited),
        Just(Step::Advance),
        Just(Step::HeartbeatFresh),
        Just(Step::HeartbeatReplay),
        Just(Step::HeartbeatForged),
        Just(Step::RequestHello),
        Just(Step::ServiceStop),
        Just(Step::PromptOpened),
    ]
}

fn arb_start() -> impl Strategy<Value = Start> {
    prop_oneof![
        Just(Start::Unlocked),
        Just(Start::Arming),
        Just(Start::LockedIdle),
        Just(Start::LockedOpen),
        Just(Start::LockedPassthrough),
        Just(Start::LockedVerifying),
        Just(Start::LockedBackoff),
        Just(Start::Unlocking),
        Just(Start::FailingClosed),
        Just(Start::OsLocked),
        Just(Start::Recovering),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn adversarial_events_from_any_reachable_state_need_a_genuine_verified_verdict_to_unlock(
        start in arb_start(),
        steps in prop::collection::vec(arb_step(), 0..16),
    ) {
        let mut controller = reach(start);
        let mut last_seq = None;
        for step in steps {
            let before = controller.state().clone();
            let mut genuine = false;
            match step {
                Step::Public { role, request } => {
                    controller.handle(Event::Public {
                        role,
                        kind: request.into_kind(),
                    });
                }
                Step::Session(notification) => {
                    controller.handle(Event::Session(notification));
                }
                Step::VerifiedBroker => {
                    let unavailable = controller.os_lock_unavailable();
                    controller.handle(Event::RequestHello);
                    if let Some(nonce) = controller.broker_nonce() {
                        genuine = matches!(before, LockState::Locked { .. })
                            || (unavailable
                                && matches!(before, LockState::FailingClosed { .. }));
                        controller.handle(Event::Verified { nonce });
                    }
                }
                Step::VerifiedStale => {
                    controller.handle(Event::RequestHello);
                    controller.handle(Event::Verified {
                        nonce: counter_nonce(9),
                    });
                }
                Step::VerifiedCounter => {
                    controller.handle(Event::Verified {
                        nonce: counter_nonce(1),
                    });
                }
                Step::SubmitSecret => {
                    let waiting = !controller.backoff_delay().is_zero();
                    let count = controller.failure_count();
                    controller.handle(Event::SubmitSecret {
                        method: MethodId::softlock_pin(),
                        secret: Secret::new("secret"),
                    });
                    if waiting {
                        prop_assert_eq!(controller.failure_count(), count);
                    }
                }
                Step::PromptThenSubmit => {
                    let waiting = !controller.backoff_delay().is_zero();
                    let count = controller.failure_count();
                    controller.handle(Event::PromptOpened {
                        method: MethodId::windows_hello(),
                    });
                    controller.handle(Event::PassthroughStarted {
                        method: MethodId::windows_hello(),
                    });
                    controller.handle(Event::VerificationStarted {
                        method: MethodId::softlock_pin(),
                    });
                    controller.handle(Event::SubmitSecret {
                        method: MethodId::softlock_pin(),
                        secret: Secret::new("secret"),
                    });
                    if waiting {
                        prop_assert_eq!(
                            controller.failure_count(),
                            count,
                            "a prompt event must not clear the backoff deadline"
                        );
                        prop_assert!(!controller.backoff_delay().is_zero());
                    }
                }
                Step::HostExited => controller.handle(Event::HostExited),
                Step::Advance => {
                    controller.handle(Event::AdvanceTime(Duration::from_millis(50)));
                }
                Step::HeartbeatFresh => {
                    let seq = controller.next_heartbeat_seq();
                    last_seq = Some(seq);
                    controller.handle(Event::Heartbeat(HeartbeatReport {
                        seq,
                        guard: healthy_guard(),
                        overlay: healthy_overlay(),
                    }));
                }
                Step::HeartbeatReplay => {
                    controller.handle(Event::Heartbeat(HeartbeatReport {
                        seq: last_seq.unwrap_or(1),
                        guard: healthy_guard(),
                        overlay: healthy_overlay(),
                    }));
                }
                Step::HeartbeatForged => {
                    controller.handle(Event::Heartbeat(HeartbeatReport {
                        seq: last_seq.unwrap_or(0).wrapping_add(100),
                        guard: healthy_guard(),
                        overlay: healthy_overlay(),
                    }));
                }
                Step::RequestHello => controller.handle(Event::RequestHello),
                Step::ServiceStop => controller.handle(Event::ServiceStopRequested),
                Step::PromptOpened => controller.handle(Event::PromptOpened {
                    method: MethodId::windows_hello(),
                }),
            }
            let os_authenticated = matches!(before, LockState::OsLocked { .. })
                && matches!(controller.state(), LockState::Unlocked);
            let entered_unlocking = !matches!(before, LockState::Unlocking { .. })
                && matches!(controller.state(), LockState::Unlocking { .. });
            let entered_unlocked = !matches!(before, LockState::Unlocked)
                && matches!(controller.state(), LockState::Unlocked);
            prop_assert!(
                !entered_unlocking || genuine,
                "entered Unlocking from {before:?} without a genuine Verified verdict"
            );
            prop_assert!(
                !entered_unlocked || genuine || os_authenticated,
                "entered Unlocked from {before:?} without a genuine Verified verdict"
            );
        }
    }
}

#[test]
fn a_matching_nonce_is_consumed_and_cannot_unlock_again() {
    let mut controller = locked_started();
    controller.handle(Event::RequestHello);
    let nonce = controller.broker_nonce().expect("broker nonce");
    let replay = LaunchNonce::from_bytes(*nonce.as_bytes());
    controller.handle(Event::Verified { nonce });
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(controller.broker_nonce().is_none());

    controller.handle(Event::LockRequested {
        source: LockSource::Hotkey,
    });
    assert!(matches!(controller.state(), LockState::Locked { .. }));
    controller.handle(Event::Verified { nonce: replay });
    assert!(
        matches!(controller.state(), LockState::Locked { .. }),
        "a consumed nonce unlocked a second time"
    );
    assert!(
        controller
            .rejection_log()
            .iter()
            .any(|rejection| rejection.event == "Verified")
    );
}

#[test]
fn adopt_uses_the_service_nonce_and_a_self_issued_one_is_not_required() {
    let mut controller = locked_started();
    let nonce = LaunchNonce::generate().expect("nonce");
    let bytes = *nonce.as_bytes();
    controller.handle(Event::AdoptLaunchNonce { nonce });
    controller.handle(Event::Verified {
        nonce: LaunchNonce::from_bytes(bytes),
    });
    assert!(matches!(controller.state(), LockState::Unlocked));
    assert!(controller.broker_nonce().is_none());
}

#[test]
fn host_loss_while_the_os_lock_is_down_retries_and_never_unlocks() {
    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut controller = started(platform);
    controller.handle(Event::LockRequested {
        source: LockSource::LocalApi,
    });
    let first = controller.os_lock_attempts();
    controller.handle(Event::HostExited);
    assert!(controller.os_lock_unavailable());
    assert!(controller.recovery_due());
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));
    let after_exit = controller.os_lock_attempts();
    assert!(after_exit > first);

    controller.acknowledge_recovery();
    assert!(!controller.recovery_due());
    controller.handle(Event::GuardDown);
    assert!(controller.recovery_due());
    assert!(controller.os_lock_attempts() > after_exit);
    controller.handle(Event::HostSilent);
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed { .. }
    ));
    assert!(
        !controller.returned_to_unlocked(),
        "host loss while the OS lock is down ended Unlocked"
    );
}

#[test]
fn published_schema_accepts_the_default_and_rejects_an_unknown_field() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/schema/config.schema.json");
    let published = std::fs::read_to_string(&path).expect("published schema");
    let generated = softlock_core::published_schema_json();
    assert_eq!(
        published.trim(),
        generated.trim(),
        "schema drifted from the Rust types"
    );
    let defaults = softlock_core::Config::initial().document().to_string();
    softlock_core::schema_accepts_document(&published, &defaults).expect("default file");
    assert!(softlock_core::Config::parse(&defaults).is_ok());
    let unknown = format!("unknown_field = true\n{defaults}");
    assert!(softlock_core::schema_accepts_document(&published, &unknown).is_err());
    let nested = format!("{defaults}\nunknown_nested = true\n");
    assert!(
        softlock_core::schema_accepts_document(&published, &nested).is_err(),
        "a nested unknown field must be rejected"
    );
    let errors = softlock_core::Config::parse(&unknown).expect_err("unknown field");
    assert!(
        errors
            .iter()
            .any(|error| error == "unknown field: unknown_field"),
        "{errors:?}"
    );
}

#[test]
fn startup_recovery_recheck_reverts_when_logon_ended_and_stays_fail_closed_on_same_logon() {
    use softlock_core::{HostPresence, StartAction, should_watch_startup_host};

    assert!(should_watch_startup_host(
        StartAction::FailClosed,
        HostPresence::Alive
    ));
    assert!(!should_watch_startup_host(
        StartAction::FailClosed,
        HostPresence::Dead
    ));
    assert!(!should_watch_startup_host(
        StartAction::FailClosed,
        HostPresence::Unknown
    ));
    assert!(!should_watch_startup_host(
        StartAction::Revert,
        HostPresence::Alive
    ));

    // Active same-logon session: re-checking recovery with FailClosed must
    // never move to Unlocked and must re-attempt the OS lock.
    let mut platform = FakePlatform::new();
    platform.fail_os_lock(true);
    let mut controller = LockController::new(platform);
    let mut journal = Journal::empty();
    journal.mark_locked();
    journal.record(JournalEntry {
        target: "DisableTaskMgr".to_string(),
        previous: None,
        new_value: "1".to_string(),
    });
    controller.handle(Event::ServiceStarted {
        journal: journal.clone(),
        session_active: true,
    });
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed {
            reason: FailReason::SessionActive
        }
    ));
    let before = controller.os_lock_attempts();
    assert!(!controller.recheck_startup_recovery(StartAction::FailClosed));
    assert!(matches!(
        controller.state(),
        LockState::FailingClosed {
            reason: FailReason::SessionActive
        }
    ));
    assert!(controller.os_lock_attempts() > before);
    assert!(!controller.returned_to_unlocked());

    // Once recovery proves the logon ended (StartAction::Revert), re-checking
    // reverts the journal cleanly and reaches Unlocked.
    assert!(controller.recheck_startup_recovery(StartAction::Revert));
    assert_eq!(controller.state(), &LockState::Unlocked);
    assert!(controller.journal().is_empty());

    // Recheck must be rejected from Locked or from a non-startup FailingClosed.
    let mut other = FakePlatform::new();
    other.fail_os_lock(true);
    let mut locked = LockController::new(other);
    locked.handle(Event::LockRequested {
        source: LockSource::App,
    });
    assert!(matches!(locked.state(), LockState::Locked { .. }));
    assert!(!locked.recheck_startup_recovery(StartAction::Revert));
    assert!(matches!(locked.state(), LockState::Locked { .. }));
    locked.handle(Event::HostExited);
    assert!(matches!(
        locked.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));
    assert!(!locked.recheck_startup_recovery(StartAction::Revert));
    assert!(matches!(
        locked.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));
}

#[test]
fn lock_screen_look_maps_every_display_mode_and_round_trips_toml() {
    use softlock_core::{
        Config, DisplayMode, HeatCheck, LockScreenLook, PowerButton, ScreenDisplay, TriState,
        UserConfig, published_schema_json, schema_accepts_document,
    };

    let schema = published_schema_json();
    for (display, dim_percent, expected_mode) in [
        (ScreenDisplay::Opaque, 50, DisplayMode::Opaque),
        (
            ScreenDisplay::Dimmed,
            65,
            DisplayMode::Dimmed { percent: 65 },
        ),
        (ScreenDisplay::Transparent, 50, DisplayMode::Transparent),
    ] {
        let mut cfg = UserConfig::default();
        cfg.lock.display = display;
        cfg.lock.dim_percent = dim_percent;
        cfg.lock.message = "Agent build running".to_string();
        cfg.lock.show_clock = false;
        cfg.keep_awake.battery_floor_percent = 25;
        cfg.keep_awake.keep_display_on = TriState::Always;
        cfg.keep_awake.heat_check = HeatCheck::Off;
        cfg.hardening.power_button = PowerButton::Default;

        let toml = cfg.to_toml_document().expect("valid config toml");
        schema_accepts_document(&schema, &toml).expect("published schema accepts generated toml");
        let parsed = Config::parse(&toml).expect("parse generated toml");
        assert_eq!(parsed.parsed(), &cfg);
        assert_eq!(
            parsed.lock_screen_look(),
            LockScreenLook {
                display: expected_mode,
                message: Some("Agent build running".to_string()),
                show_clock: false,
                ..LockScreenLook::default()
            }
        );
    }

    let mut bad_dim = UserConfig::default();
    bad_dim.lock.display = ScreenDisplay::Dimmed;
    bad_dim.lock.dim_percent = 95;
    assert!(bad_dim.to_toml_document().is_err());

    let mut bad_floor = UserConfig::default();
    bad_floor.keep_awake.battery_floor_percent = 3;
    assert!(bad_floor.to_toml_document().is_err());
    bad_floor.keep_awake.battery_floor_percent = 55;
    assert!(bad_floor.to_toml_document().is_err());
}

#[test]
fn status_response_carries_optional_service_version_and_last_self_check() {
    let status = ResponseKind::Status {
        state: StateName::Unlocked,
        lock_source: None,
        guard: healthy_guard(),
        overlay: healthy_overlay(),
        last_fallback: None,
        service_version: Some("0.1.0".to_string()),
        last_self_check_utc_ms: Some(1_763_635_620_000),
        disk_encryption: Some(softlock_core::DiskEncryption::On),
        fail_closed_acknowledged: Some(true),
    };
    let json = softlock_core::message_json(42, &status).expect("status json");
    assert!(json.contains("\"service_version\":\"0.1.0\""), "{json}");
    assert!(
        json.contains("\"last_self_check_utc_ms\":1763635620000"),
        "{json}"
    );
}

#[test]
fn hello_reported_as_not_enrolled_hides_the_option() {
    use softlock_core::{HelloAvailability, offered_unlock_methods};

    let configured = vec![
        "windows_hello".to_string(),
        "account_password".to_string(),
        "softlock_pin".to_string(),
    ];

    let enrolled = offered_unlock_methods(&configured, HelloAvailability::Available, true, true);
    assert_eq!(
        enrolled,
        vec![
            MethodId::windows_hello(),
            MethodId::os_password(),
            MethodId::softlock_pin(),
        ]
    );

    let not_enrolled =
        offered_unlock_methods(&configured, HelloAvailability::NotEnrolled, true, true);
    assert!(
        !not_enrolled.contains(&MethodId::windows_hello()),
        "Windows Hello must be hidden when NotEnrolled: {not_enrolled:?}"
    );
    assert_eq!(
        not_enrolled,
        vec![MethodId::os_password(), MethodId::softlock_pin()]
    );

    let unavailable =
        offered_unlock_methods(&configured, HelloAvailability::Unavailable, false, true);
    assert_eq!(unavailable, vec![MethodId::os_password()]);
}

#[test]
fn broker_verdict_round_trips_on_private_channel_and_fails_public_decode() {
    use softlock_core::{
        BrokerToService, BrokerVerdictKind, HelloAvailability, broker_verdict_frame,
        decode_broker_frame, decode_request_frame,
    };

    let nonce = LaunchNonce::generate().expect("nonce");
    let frame = broker_verdict_frame(
        7,
        BrokerVerdictKind::Verified,
        HelloAvailability::Available,
        &nonce,
    )
    .expect("broker verdict frame");

    assert!(
        decode_request_frame(&frame).is_err(),
        "BrokerVerdict must never decode on the public pipe"
    );

    let decoded = decode_broker_frame(&frame).expect("decode private broker verdict");
    match decoded {
        BrokerToService::BrokerVerdict {
            verdict,
            availability,
            nonce: got,
        } => {
            assert_eq!(verdict, BrokerVerdictKind::Verified);
            assert_eq!(availability, HelloAvailability::Available);
            assert!(got.eq_ct(&nonce));
        }
    }
}

#[test]
fn remote_session_hook_reports_fake_session_and_policy_defaults_to_hide_desktop_disabled() {
    use softlock_core::{RemotePassPolicy, RemotePassSection, UserConfig};

    let defaults = UserConfig::default();
    assert_eq!(defaults.remote_pass, RemotePassSection::default());
    assert!(!defaults.remote_pass.enabled);
    assert_eq!(defaults.remote_pass.policy, RemotePassPolicy::HideDesktop);

    let mut platform = FakePlatform::new();
    platform.set_remote_session_connected(true);
    let controller = started(platform);
    assert!(controller.remote_session_connected());
    assert!(!controller.remote_pass_enabled());
    assert_eq!(
        controller.remote_pass_policy(),
        RemotePassPolicy::HideDesktop
    );

    let mut event_controller = started(FakePlatform::new());
    assert!(!event_controller.remote_session_connected());
    event_controller.handle(Event::RemoteSessionChanged { connected: true });
    assert!(event_controller.remote_session_connected());
    assert!(!event_controller.remote_pass_enabled());
}

#[test]
fn fake_remote_session_host_crash_or_failed_os_lock_never_ends_unlocked() {
    // Case 1: Fake connected remote session + killed lock host -> OS lock succeeds -> OsLocked (not Unlocked).
    let mut platform_ok = FakePlatform::new();
    platform_ok.set_remote_session_connected(true);
    let mut controller_ok = started(platform_ok);
    controller_ok.handle(Event::LockRequested {
        source: LockSource::App,
    });
    assert!(matches!(controller_ok.state(), LockState::Locked { .. }));
    controller_ok.handle(Event::HostExited);
    assert!(matches!(
        controller_ok.state(),
        LockState::OsLocked {
            after_fail: Some(FailReason::HostExited)
        }
    ));
    assert!(!controller_ok.returned_to_unlocked());

    // Case 2: Fake connected remote session + killed lock host + both OS-lock attempts failing -> FailingClosed (never Unlocked).
    let mut platform_fail = FakePlatform::new();
    platform_fail.set_remote_session_connected(true);
    platform_fail.fail_os_lock(true);
    let mut controller_fail = started(platform_fail);
    controller_fail.handle(Event::LockRequested {
        source: LockSource::App,
    });
    assert!(matches!(controller_fail.state(), LockState::Locked { .. }));
    controller_fail.handle(Event::HostExited);
    assert!(matches!(
        controller_fail.state(),
        LockState::FailingClosed {
            reason: FailReason::HostExited
        }
    ));
    assert!(controller_fail.recovery_due());
    assert!(!controller_fail.returned_to_unlocked());

    // Even a second failed OS-lock attempt keeps FailingClosed and never unlocks.
    controller_fail.handle(Event::GuardDown);
    assert!(matches!(
        controller_fail.state(),
        LockState::FailingClosed { .. }
    ));
    assert!(!controller_fail.returned_to_unlocked());
}

#[test]
fn removing_the_last_unlock_method_is_rejected_with_a_field_error() {
    let empty_methods =
        "schema_version = 1\n\n[unlock]\nmethods = []\nsoftlock_pin_enabled = false\n";
    let errors = softlock_core::Config::parse(empty_methods)
        .expect_err("empty unlock.methods must fail with a field error");
    assert!(
        errors.iter().any(|e| e.contains("unlock.methods")),
        "expected unlock.methods field error, got {errors:?}"
    );

    let unknown = "schema_version = 1\n\n[unlock]\nmethods = [\"magic\"]\n";
    let unknown_errors = softlock_core::Config::parse(unknown)
        .expect_err("unknown unlock method must fail with a field error");
    assert!(
        unknown_errors.iter().any(|e| e.contains("unlock.methods")),
        "expected unlock.methods field error, got {unknown_errors:?}"
    );
}

#[test]
fn pause_policy_excludes_every_protected_and_system_process_with_reason() {
    use softlock_core::{
        PauseContext, PauseJournal, PauseJournalEntry, PauseMode, PauseSkipReason, ProcessSnapshot,
        collect_process_tree, evaluate_pause_target, list_running_app_candidates,
        matches_journaled_process,
    };

    let base = |pid: u32, parent: u32, path: &str| ProcessSnapshot {
        pid,
        parent_pid: parent,
        start_time_100ns: 1000 + u64::from(pid),
        image_path: path.to_string(),
        display_name: String::new(),
        session_id: 1,
        owner_matches: true,
        elevated: false,
        is_product_process: false,
        is_system_root: false,
        is_critical_or_protected: false,
        is_security_product: false,
    };

    let mut product_proc = base(10, 1, r"C:\Program Files\App\softlock-service.exe");
    product_proc.is_product_process = true;

    let mut sys_proc = base(11, 1, r"C:\Windows\System32\svchost.exe");
    sys_proc.is_system_root = true;

    let mut crit_proc = base(12, 1, r"C:\Program Files\Vendor\crit.exe");
    crit_proc.is_critical_or_protected = true;

    let mut sec_proc = base(13, 1, r"C:\Program Files\AV\defender.exe");
    sec_proc.is_security_product = true;

    let mut other_user = base(14, 1, r"C:\Apps\other.exe");
    other_user.owner_matches = false;

    let mut other_session = base(15, 1, r"C:\Apps\session2.exe");
    other_session.session_id = 2;

    let mut elevated = base(16, 1, r"C:\Apps\admin.exe");
    elevated.elevated = true;

    let fg_root = base(20, 1, r"C:\Apps\editor.exe");
    let fg_child = base(21, 20, r"C:\Apps\editor-worker.exe");
    let req_root = base(30, 1, r"C:\Apps\launcher.exe");
    let req_child = base(31, 30, r"C:\Apps\launcher-helper.exe");
    let call_app = base(40, 1, r"C:\Apps\Zoom\Zoom.exe");
    let chat_app = base(50, 1, r"C:\Apps\Chat\chat.exe");

    let all = vec![
        product_proc.clone(),
        sys_proc.clone(),
        crit_proc.clone(),
        sec_proc.clone(),
        other_user.clone(),
        other_session.clone(),
        elevated.clone(),
        fg_root.clone(),
        fg_child.clone(),
        req_root.clone(),
        req_child.clone(),
        call_app.clone(),
        chat_app.clone(),
    ];

    let ctx = PauseContext {
        owner_session: 1,
        foreground_tree_pids: collect_process_tree(20, &all),
        requester_tree_pids: collect_process_tree(30, &all),
    };

    assert_eq!(
        evaluate_pause_target(&product_proc, &ctx),
        Err(PauseSkipReason::ProductProcess)
    );
    assert_eq!(
        evaluate_pause_target(&sys_proc, &ctx),
        Err(PauseSkipReason::SystemRoot)
    );
    assert_eq!(
        evaluate_pause_target(&crit_proc, &ctx),
        Err(PauseSkipReason::CriticalOrProtected)
    );
    assert_eq!(
        evaluate_pause_target(&sec_proc, &ctx),
        Err(PauseSkipReason::SecurityProduct)
    );
    assert_eq!(
        evaluate_pause_target(&other_user, &ctx),
        Err(PauseSkipReason::OtherSessionOrUser)
    );
    assert_eq!(
        evaluate_pause_target(&other_session, &ctx),
        Err(PauseSkipReason::OtherSessionOrUser)
    );
    assert_eq!(
        evaluate_pause_target(&elevated, &ctx),
        Err(PauseSkipReason::Elevated)
    );
    assert_eq!(
        evaluate_pause_target(&fg_child, &ctx),
        Err(PauseSkipReason::ForegroundTree)
    );
    assert_eq!(
        evaluate_pause_target(&req_child, &ctx),
        Err(PauseSkipReason::RequesterTree)
    );
    assert_eq!(evaluate_pause_target(&chat_app, &ctx), Ok(()));

    let candidates = list_running_app_candidates(&all, &ctx);
    let suggested: Vec<&str> = candidates
        .iter()
        .filter(|c| c.suggested)
        .map(|c| c.path.as_str())
        .collect();
    assert_eq!(suggested, vec![r"C:\Apps\Chat\chat.exe"]);
    let zoom = candidates
        .iter()
        .find(|c| c.path.ends_with("Zoom.exe"))
        .expect("Zoom candidate");
    assert!(!zoom.suggested);
    assert_eq!(
        zoom.skip_reason,
        Some(PauseSkipReason::CallRecordingOrRemote)
    );

    // PID + start time reuse check
    let mut journal = PauseJournal::default();
    let entry = PauseJournalEntry {
        pid: 50,
        start_time_100ns: 1050,
        image_path: chat_app.image_path.clone(),
        mode: PauseMode::Efficiency,
        prev_eco_qos: false,
        prev_priority_class: 0x20,
    };
    journal.record(entry.clone());
    assert!(matches_journaled_process(&entry, 50, 1050));
    assert!(!matches_journaled_process(&entry, 50, 9999));
}

#[test]
fn disk_encryption_mapping_covers_bitlocker_and_manage_bde_outputs() {
    use softlock_core::{DiskEncryption, map_bitlocker_protection_status, parse_manage_bde_status};

    assert_eq!(
        map_bitlocker_protection_status(Some(1), Some(1)),
        DiskEncryption::On
    );
    assert_eq!(
        map_bitlocker_protection_status(Some(0), Some(0)),
        DiskEncryption::Off
    );
    assert_eq!(
        map_bitlocker_protection_status(Some(2), Some(1)),
        DiskEncryption::On
    );
    assert_eq!(
        map_bitlocker_protection_status(Some(2), Some(0)),
        DiskEncryption::Off
    );
    assert_eq!(
        map_bitlocker_protection_status(Some(2), Some(2)),
        DiskEncryption::Unknown
    );
    assert_eq!(
        map_bitlocker_protection_status(None, None),
        DiskEncryption::Unknown
    );
    assert!(DiskEncryption::Off.recommends_enabling());
    assert!(!DiskEncryption::On.recommends_enabling());
    assert!(!DiskEncryption::Unknown.recommends_enabling());

    let bde_on = "\
Volume C: [Windows]
    Size:                 475.80 GB
    BitLocker Version:    2.0
    Conversion Status:    Used Space Only Encrypted
    Percentage Encrypted: 100.0%
    Protection Status:    Protection On
";
    assert_eq!(parse_manage_bde_status(bde_on), DiskEncryption::On);

    let bde_off = "\
Volume C: [Windows]
    Conversion Status:    Fully Decrypted
    Protection Status:    Protection Off
";
    assert_eq!(parse_manage_bde_status(bde_off), DiskEncryption::Off);

    let bde_conversion_only = "Conversion Status: Fully Encrypted\n";
    assert_eq!(
        parse_manage_bde_status(bde_conversion_only),
        DiskEncryption::On
    );
    assert_eq!(parse_manage_bde_status(""), DiskEncryption::Unknown);
    assert_eq!(
        parse_manage_bde_status("ERROR: An error occurred"),
        DiskEncryption::Unknown
    );
}

#[test]
fn lock_is_refused_until_fail_closed_disclosure_is_acknowledged() {
    let mut controller = LockController::new(FakePlatform::new());
    controller.set_fail_closed_acknowledged(false);

    // Non-App role cannot acknowledge
    controller.handle(Event::Public {
        role: Role::LockClient,
        kind: RequestKind::AcknowledgeFailClosed,
    });
    assert_eq!(
        controller.last_response(),
        Some(&ResponseKind::Unauthorized)
    );
    assert!(!controller.fail_closed_acknowledged());

    // Lock is refused until acknowledged
    controller.handle(Event::Public {
        role: Role::App,
        kind: RequestKind::Lock {
            source: LockSource::App,
            note: None,
        },
    });
    assert_eq!(
        controller.last_response(),
        Some(&ResponseKind::NeedsConfirmation {
            fields: vec!["fail_closed_disclosure".to_string()],
        })
    );
    assert!(matches!(controller.state(), LockState::Unlocked));

    // App acknowledges disclosure
    controller.handle(Event::Public {
        role: Role::App,
        kind: RequestKind::AcknowledgeFailClosed,
    });
    assert_eq!(controller.last_response(), Some(&ResponseKind::Ok));
    assert!(controller.fail_closed_acknowledged());

    // Now Lock is accepted
    controller.handle(Event::Public {
        role: Role::App,
        kind: RequestKind::Lock {
            source: LockSource::App,
            note: None,
        },
    });
    assert_eq!(controller.last_response(), Some(&ResponseKind::Accepted));
    assert!(matches!(controller.state(), LockState::Locked { .. }));
}
