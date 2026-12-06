//! Doc lint. README and CONTRIBUTING keep the sentences the spec requires.

mod common;

use std::fs;

const FAIL_CLOSED: &str = "If SoftLock fails while locked, it switches to the real Windows lock, and your agents will pause until you sign in.";
const SMARTSCREEN: &str = "More info → Run anyway";
const OPEN_CORE: &str = "Planned paid features are never added to this repository. That includes allowlists, rules, fleet management, remote triggers, and the command-line tool.";
const DCO: &str =
    "A DCO sign-off (Signed-off-by) becomes required once outside pull requests start.";

#[test]
fn readme_states_fail_closed_and_the_unsigned_smartscreen_step() {
    let readme = read_repo("README.md");
    assert!(
        readme.contains("pre-release"),
        "README must say the project is pre-release"
    );
    assert!(
        readme.contains("unsigned"),
        "README must say builds are unsigned"
    );
    assert!(
        readme.contains(FAIL_CLOSED),
        "README is missing the fail-closed sentence"
    );
    assert!(
        readme.contains(SMARTSCREEN),
        "README is missing the SmartScreen note"
    );
}

#[test]
fn contributing_states_the_open_core_rule_and_the_dco_note() {
    let contributing = read_repo("CONTRIBUTING.md");
    assert!(
        contributing.contains(OPEN_CORE),
        "CONTRIBUTING is missing the open-core rule"
    );
    assert!(
        contributing.contains(DCO),
        "CONTRIBUTING is missing the DCO note"
    );
}

#[test]
fn terms_contains_fail_closed_sentence_and_required_disclaimers() {
    let terms = read_repo("docs/TERMS.md");
    assert!(
        terms.contains(FAIL_CLOSED),
        "docs/TERMS.md is missing the exact fail-closed sentence"
    );
    let lower = terms.to_ascii_lowercase();
    assert!(
        lower.contains("not anti-theft"),
        "docs/TERMS.md must state SoftLock is not anti-theft"
    );
    assert!(
        lower.contains("not a substitute for disk encryption"),
        "docs/TERMS.md must state SoftLock is not a substitute for disk encryption"
    );
}

#[test]
fn user_guide_has_what_it_doesnt_protect_section_and_recovery_and_service_docs_exist() {
    let guide = read_repo("docs/USER_GUIDE.md");
    assert!(
        guide
            .to_ascii_lowercase()
            .contains("what it doesn't protect"),
        "docs/USER_GUIDE.md must contain a 'What it doesn't protect' section"
    );
    let recovery = read_repo("docs/RECOVERY.md");
    assert!(
        recovery.contains("Repair SoftLock settings"),
        "docs/RECOVERY.md must document the Start menu repair command"
    );
    let service = read_repo("docs/SERVICE.md");
    assert!(
        service.contains(FAIL_CLOSED),
        "docs/SERVICE.md must contain the exact fail-closed sentence"
    );
}

fn read_repo(name: &str) -> String {
    let path = common::repo_root().join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("missing {}: {error}", path.display()))
}
