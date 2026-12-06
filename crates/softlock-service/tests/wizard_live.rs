//! Seam 3 live checks for Issue #29 (first-run setup wizard):
//! 1. The Windows runner reports a valid system-volume DiskEncryption status (On, Off, or Unknown).
//! 2. The guided test lock locks cleanly and returns to Unlocked after unlock.

use softlock_core::{
    BrokerVerdictKind, DiskEncryption, EncryptionStatus, HelloAvailability, LockSource, LockState,
    RequestKind, ResponseKind, Role, broker_verdict_frame, decode_broker_frame,
};
use softlock_service::{
    Authority, OsLock, ServicePlatform, encryption::query_system_volume_encryption,
};

#[test]
fn windows_runner_reports_valid_disk_encryption_status() {
    let direct = query_system_volume_encryption();
    assert!(
        matches!(
            direct,
            DiskEncryption::On | DiskEncryption::Off | DiskEncryption::Unknown
        ),
        "expected On, Off, or Unknown from live runner, got {direct:?}"
    );

    let platform = ServicePlatform::new(OsLock::Fails);
    let via_trait = platform.system_volume();
    assert_eq!(via_trait, direct);
}

#[test]
fn guided_test_lock_locks_and_returns_cleanly_after_unlock() {
    let mut authority = Authority::new(ServicePlatform::new(OsLock::Fails), true);
    authority.set_fail_closed_acknowledged(false);

    // Refused before disclosure acknowledgment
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

    // Acknowledge disclosure as part of wizard step 3
    assert_eq!(
        authority.handle_public(Role::App, RequestKind::AcknowledgeFailClosed),
        ResponseKind::Ok
    );

    // Step 10: Guided test lock
    assert_eq!(
        authority.handle_public(
            Role::App,
            RequestKind::Lock {
                source: LockSource::App,
                note: Some("Guided 10-second test lock".to_string()),
            },
        ),
        ResponseKind::Accepted
    );
    assert!(matches!(authority.state(), LockState::Locked { .. }));

    // Unlock via Broker nonce returns cleanly to Unlocked
    let nonce = authority
        .begin_hello_unlock()
        .expect("broker nonce for guided test lock");
    let frame = broker_verdict_frame(
        1,
        BrokerVerdictKind::Verified,
        HelloAvailability::Available,
        &nonce,
    )
    .expect("broker frame");
    let msg = decode_broker_frame(&frame).expect("decode broker frame");
    assert_eq!(authority.accept_broker(msg), Ok(true));
    assert_eq!(authority.state(), &LockState::Unlocked);
}
