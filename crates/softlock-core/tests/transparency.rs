//! Verifies the single-source service transparency page used by both the
//! Windows installer (RTF) and the App's "About the background service" page,
//! and tests the uninstall guard rules.

mod common;

use std::fs;

use softlock_core::{
    PRODUCT_DISPLAY_NAME, ProductState, SERVICE_DISPLAY_NAME, UninstallAction,
    service_transparency_doc, service_transparency_plain_text, service_transparency_rtf,
    uninstall_action,
};

#[test]
fn installer_rtf_matches_the_shared_transparency_source_byte_for_byte() {
    let path = common::repo_root().join("installer/windows/service-transparency.rtf");
    let on_disk = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("missing {}: {error}", path.display()));
    let generated = service_transparency_rtf();
    assert_eq!(
        on_disk.replace("\r\n", "\n"),
        generated.replace("\r\n", "\n"),
        "installer/windows/service-transparency.rtf drifted from service-transparency.json"
    );
}

#[test]
fn transparency_copy_covers_required_topics_and_uses_name_constants() {
    let doc = service_transparency_doc();
    let text = service_transparency_plain_text();
    assert!(text.contains(PRODUCT_DISPLAY_NAME));
    assert!(text.contains(SERVICE_DISPLAY_NAME));
    assert!(!text.contains("{productName}"));
    assert!(!text.contains("{serviceDisplayName}"));
    assert!(text.contains(&format!(
        "If {PRODUCT_DISPLAY_NAME} fails while locked, it switches to the real Windows lock, and your agents will pause until you sign in."
    )));
    let ids: Vec<&str> = doc.sections.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "what-it-is",
            "why-admin",
            "changes-while-locked",
            "never-does",
            "how-to-remove",
        ]
    );
    assert!(text.contains("No network connections except optional update checks"));
    assert!(text.contains("No telemetry"));
    assert!(text.contains("No reading"));
    assert!(text.contains("Uninstall is refused while the computer is locked"));
}

#[test]
fn uninstall_is_refused_in_every_locked_state_or_with_a_locked_journal() {
    assert_eq!(
        uninstall_action(Some(ProductState::Unlocked), false),
        UninstallAction::Allow
    );
    assert_eq!(uninstall_action(None, false), UninstallAction::Allow);
    for state in [
        ProductState::Locked,
        ProductState::Arming,
        ProductState::Unlocking,
        ProductState::FailingClosed,
        ProductState::Recovering,
        ProductState::OsLocked,
    ] {
        assert_eq!(
            uninstall_action(Some(state), false),
            UninstallAction::Refuse,
            "uninstall allowed in state {state:?}"
        );
    }
    assert_eq!(
        uninstall_action(Some(ProductState::Unlocked), true),
        UninstallAction::Refuse
    );
    assert_eq!(uninstall_action(None, true), UninstallAction::Refuse);
}
