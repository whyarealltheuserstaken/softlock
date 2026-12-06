//! Keep-awake / inhibit and suspend mode probes.

use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use serde_json::json;

use crate::detect::DetectedConfig;
use crate::report::{TestRow, empty_measurements};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemSleep {
    pub current: String,
    pub available: Vec<String>,
}

pub fn parse_power_state(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn parse_mem_sleep(text: &str) -> MemSleep {
    let mut current = String::new();
    let mut available = Vec::new();
    for token in text.split_whitespace() {
        if let Some(inner) = token.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            current = inner.to_string();
            available.push(inner.to_string());
        } else {
            available.push(token.to_string());
        }
    }
    if current.is_empty() {
        current = available
            .first()
            .cloned()
            .unwrap_or_else(|| "unknown".into());
    }
    MemSleep { current, available }
}

pub fn parse_inhibit_list(text: &str, who: &str) -> bool {
    text.lines().any(|line| line.contains(who))
}

pub fn parse_lid_closed_property(text: &str) -> Option<bool> {
    match text.trim() {
        "b true" | "true" => Some(true),
        "b false" | "false" => Some(false),
        _ => None,
    }
}

pub fn parse_locked_hint(text: &str) -> Option<bool> {
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("LockedHint=") {
            return match value.trim() {
                "yes" => Some(true),
                "no" => Some(false),
                _ => None,
            };
        }
    }
    None
}

pub fn environment_refusal(stderr: &str) -> bool {
    let text = stderr.to_ascii_lowercase();
    const NEEDLES: &[&str] = &[
        "no medium",
        "failed to connect to bus",
        "not supported",
        "access denied",
        "permission denied",
        "no session",
        "cannot inhibit",
        "interactive authentication",
        "not been booted with systemd",
        "connection refused",
        "host is down",
        "operation not permitted",
        "no such file",
    ];
    NEEDLES.iter().any(|needle| text.contains(needle))
}

pub fn parse_prepare_for_sleep(line: &str) -> Option<bool> {
    let l = line.to_ascii_lowercase();
    if l.contains("prepareforsleep") && (l.contains("true") || l.contains("boolean true")) {
        return Some(true);
    }
    if l.contains("prepareforsleep") && (l.contains("false") || l.contains("boolean false")) {
        return Some(false);
    }
    if l.contains("system resumed") {
        return Some(false);
    }
    if l.contains("suspending system") {
        return Some(true);
    }
    None
}

pub fn suspend_modes_row(config: &DetectedConfig) -> TestRow {
    let mut measurements = empty_measurements();
    measurements.insert("states".into(), json!(config.suspend_states));
    measurements.insert("mem_sleep".into(), json!(config.mem_sleep));
    if config.suspend_states.is_empty() {
        return TestRow::skip(
            "power.suspend.modes",
            "Read suspend states (never issue them)",
            "not-applicable",
            false,
            false,
            "no /sys/power/state",
            measurements,
        );
    }
    TestRow::pass(
        "power.suspend.modes",
        "Read suspend states (never issue them)",
        false,
        false,
        format!(
            "states={} mem_sleep={}",
            config.suspend_states.join(","),
            config.mem_sleep.clone().unwrap_or_else(|| "n/a".into())
        ),
        measurements,
    )
}

const INHIBIT_WHO: &str = "linux-hardware-suite";
const INHIBIT_HOLD_POLLS: usize = 30;
const INHIBIT_RELEASE_POLLS: usize = 20;
const INHIBIT_POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq, Eq)]
enum InhibitOutcome {
    ListedAndReleased { polls: usize },
    NotListed { polls: usize, last_list: String },
    StillListedAfterRelease,
    Refused(String),
}

pub fn inhibit_row(config: &DetectedConfig, ci: bool) -> TestRow {
    let has_tool = which("systemd-inhibit").is_some();
    if !config.logind || !has_tool {
        let reason = match (config.logind, has_tool) {
            (false, false) => "no logind and no systemd-inhibit",
            (false, true) => "logind is not running",
            (true, false) => "systemd-inhibit is not installed",
            (true, true) => unreachable!(),
        };
        return TestRow::skip(
            "power.inhibit.logind",
            "Take and release a logind idle inhibit",
            "not-applicable",
            false,
            false,
            reason,
            empty_measurements(),
        );
    }
    inhibit_row_from_outcome(take_and_release_inhibit(), ci)
}

fn inhibit_row_from_outcome(outcome: InhibitOutcome, ci: bool) -> TestRow {
    let mut measurements = empty_measurements();
    match outcome {
        InhibitOutcome::ListedAndReleased { polls } => {
            measurements.insert("listed_while_held".into(), json!(true));
            measurements.insert("list_polls".into(), json!(polls));
            TestRow::pass(
                "power.inhibit.logind",
                "Take and release a logind idle inhibit",
                false,
                false,
                "inhibit listed then released",
                measurements,
            )
        }
        InhibitOutcome::NotListed { polls, last_list } => {
            measurements.insert("listed_while_held".into(), json!(false));
            measurements.insert("list_polls".into(), json!(polls));
            if !last_list.is_empty() {
                let snippet: String = last_list.chars().take(400).collect();
                measurements.insert("last_list".into(), json!(snippet));
            }
            TestRow::fail(
                "power.inhibit.logind",
                "Take and release a logind idle inhibit",
                false,
                false,
                "list did not name us",
                measurements,
            )
        }
        InhibitOutcome::StillListedAfterRelease => {
            measurements.insert("listed_while_held".into(), json!(true));
            measurements.insert("still_listed_after_release".into(), json!(true));
            TestRow::fail(
                "power.inhibit.logind",
                "Take and release a logind idle inhibit",
                false,
                false,
                "inhibit still listed after release",
                measurements,
            )
        }
        InhibitOutcome::Refused(err) => {
            measurements.insert("stderr".into(), json!(err));
            if ci && environment_refusal(&err) {
                TestRow::skip(
                    "power.inhibit.logind",
                    "Take and release a logind idle inhibit",
                    "ci",
                    false,
                    false,
                    err,
                    measurements,
                )
            } else {
                TestRow::fail(
                    "power.inhibit.logind",
                    "Take and release a logind idle inhibit",
                    false,
                    false,
                    err,
                    measurements,
                )
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_inhibit_probe<CheckChild, List, Release, Sleep>(
    who: &str,
    hold_polls: usize,
    release_polls: usize,
    poll_interval: Duration,
    mut check_child: CheckChild,
    mut list: List,
    mut release: Release,
    mut sleep: Sleep,
) -> InhibitOutcome
where
    CheckChild: FnMut() -> Option<String>,
    List: FnMut() -> Option<(String, String)>,
    Release: FnMut(),
    Sleep: FnMut(Duration),
{
    // logind publishes the lock asynchronously after systemd-inhibit starts,
    // so poll the live holder rather than taking one fixed sample.
    let mut shown_at = None;
    let mut last_list = String::new();
    for attempt in 1..=hold_polls.max(1) {
        if let Some(exit_err) = check_child() {
            return InhibitOutcome::Refused(exit_err);
        }
        if let Some((stdout, stderr)) = list() {
            last_list = if stdout.trim().is_empty() {
                stderr.trim().to_string()
            } else {
                stdout.trim().to_string()
            };
            if parse_inhibit_list(&stdout, who) || parse_inhibit_list(&stderr, who) {
                shown_at = Some(attempt);
                break;
            }
        }
        if attempt < hold_polls {
            sleep(poll_interval);
        }
    }
    release();
    let Some(polls) = shown_at else {
        return InhibitOutcome::NotListed {
            polls: hold_polls.max(1),
            last_list,
        };
    };
    for attempt in 1..=release_polls.max(1) {
        let still_listed = list()
            .map(|(stdout, stderr)| {
                parse_inhibit_list(&stdout, who) || parse_inhibit_list(&stderr, who)
            })
            .unwrap_or(false);
        if !still_listed {
            return InhibitOutcome::ListedAndReleased { polls };
        }
        if attempt < release_polls {
            sleep(poll_interval);
        }
    }
    InhibitOutcome::StillListedAfterRelease
}

fn take_and_release_inhibit() -> InhibitOutcome {
    let child = match Command::new("systemd-inhibit")
        .args([
            "--what=idle:sleep",
            &format!("--who={INHIBIT_WHO}"),
            "--why=suite",
            "--mode=block",
            "sleep",
            "8",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) => return InhibitOutcome::Refused(format!("systemd-inhibit: {err}")),
    };
    let child = std::cell::RefCell::new(child);
    run_inhibit_probe(
        INHIBIT_WHO,
        INHIBIT_HOLD_POLLS,
        INHIBIT_RELEASE_POLLS,
        INHIBIT_POLL_INTERVAL,
        || {
            let mut guard = child.borrow_mut();
            match guard.try_wait() {
                Ok(Some(status)) => {
                    let err = read_stderr(&mut guard);
                    Some(format!("systemd-inhibit exited {status}: {err}"))
                }
                _ => None,
            }
        },
        || {
            Command::new("systemd-inhibit")
                .arg("--list")
                .output()
                .ok()
                .map(|out| {
                    (
                        String::from_utf8_lossy(&out.stdout).into_owned(),
                        String::from_utf8_lossy(&out.stderr).into_owned(),
                    )
                })
        },
        || {
            let mut guard = child.borrow_mut();
            let _ = guard.kill();
            let _ = guard.wait();
        },
        thread::sleep,
    )
}

fn read_stderr(child: &mut std::process::Child) -> String {
    let mut text = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = std::io::Read::read_to_string(&mut pipe, &mut text);
    }
    text
}

pub fn refuse_suspend_row() -> TestRow {
    let mut measurements = empty_measurements();
    measurements.insert("issued_suspend".into(), json!(false));
    TestRow::pass(
        "power.suspend.not-issued",
        "Automated run never writes /sys/power/state",
        false,
        false,
        "no suspend issued",
        measurements,
    )
}

fn which(bin: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let p = dir.join(bin);
            p.is_file().then_some(p)
        })
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use super::{
        INHIBIT_WHO, InhibitOutcome, environment_refusal, inhibit_row_from_outcome,
        parse_inhibit_list, parse_lid_closed_property, parse_locked_hint, parse_mem_sleep,
        parse_power_state, parse_prepare_for_sleep, run_inhibit_probe,
    };

    #[test]
    fn power_state_tokens() {
        assert_eq!(
            parse_power_state("freeze mem disk\n"),
            vec!["freeze", "mem", "disk"]
        );
    }

    #[test]
    fn mem_sleep_brackets() {
        let m = parse_mem_sleep("s2idle [deep]\n");
        assert_eq!(m.current, "deep");
        assert_eq!(m.available, vec!["s2idle", "deep"]);
    }

    #[test]
    fn inhibit_who() {
        let text = "WHO                          UID  PID  COMM\nlinux-hardware-suite         1000 12   sleep\n";
        assert!(parse_inhibit_list(text, "linux-hardware-suite"));
        assert!(!parse_inhibit_list(text, "other"));
    }

    #[test]
    fn lid_and_sleep_lines() {
        assert_eq!(parse_lid_closed_property("b false"), Some(false));
        assert_eq!(parse_lid_closed_property("b true"), Some(true));
        assert_eq!(parse_locked_hint("LockedHint=yes\n"), Some(true));
        assert_eq!(parse_locked_hint("LockedHint=no\n"), Some(false));
        assert_eq!(parse_locked_hint("BlockInhibited=yes\n"), None);
        assert_eq!(
            parse_prepare_for_sleep("PrepareForSleep boolean true"),
            Some(true)
        );
        assert_eq!(parse_prepare_for_sleep("System resumed."), Some(false));
    }

    #[test]
    fn inhibit_refusal_fails_outside_ci() {
        let stderr = "Failed to connect to bus: No medium found";
        assert!(environment_refusal(stderr));
        assert!(!environment_refusal("list did not name us"));
    }

    #[test]
    fn delayed_inhibit_listing_passes_and_true_miss_fails() {
        let released = Cell::new(false);
        let calls = Cell::new(0usize);
        let delayed = run_inhibit_probe(
            INHIBIT_WHO,
            6,
            4,
            Duration::from_millis(10),
            || None,
            || {
                let n = calls.get() + 1;
                calls.set(n);
                if released.get() {
                    Some(("No inhibitors.\n".into(), String::new()))
                } else if n < 4 {
                    Some((
                        "WHO UID PID COMM\nModemManager 0 100 mm\n".into(),
                        String::new(),
                    ))
                } else {
                    Some((
                        format!("WHO UID PID COMM\n{INHIBIT_WHO} 1000 42 sleep\n"),
                        String::new(),
                    ))
                }
            },
            || released.set(true),
            |_| {},
        );
        assert_eq!(delayed, InhibitOutcome::ListedAndReleased { polls: 4 });
        assert!(released.get());
        let pass_row = inhibit_row_from_outcome(delayed, true);
        assert_eq!(pass_row.status, "pass");

        let miss_released = Cell::new(false);
        let miss = run_inhibit_probe(
            INHIBIT_WHO,
            4,
            2,
            Duration::from_millis(10),
            || None,
            || {
                Some((
                    "WHO UID PID COMM\nModemManager 0 100 mm\n".into(),
                    String::new(),
                ))
            },
            || miss_released.set(true),
            |_| {},
        );
        assert!(miss_released.get());
        assert!(matches!(miss, InhibitOutcome::NotListed { polls: 4, .. }));
        let fail_row = inhibit_row_from_outcome(miss, true);
        assert_eq!(fail_row.status, "fail");
        assert_eq!(fail_row.detail, "list did not name us");
    }

    #[test]
    fn inhibit_refusal_skips_only_in_ci_and_still_listed_fails() {
        let refused = InhibitOutcome::Refused(
            "systemd-inhibit exited exit status: 1: Failed to connect to bus: No medium found"
                .into(),
        );
        let ci_row = inhibit_row_from_outcome(refused.clone(), true);
        assert_eq!(ci_row.status, "skip");
        assert_eq!(ci_row.skip_reason.as_deref(), Some("ci"));
        assert!(ci_row.detail.contains("No medium found"));

        let local_row = inhibit_row_from_outcome(refused, false);
        assert_eq!(local_row.status, "fail");

        let stuck = inhibit_row_from_outcome(InhibitOutcome::StillListedAfterRelease, true);
        assert_eq!(stuck.status, "fail");
        assert_eq!(stuck.detail, "inhibit still listed after release");
    }
}
