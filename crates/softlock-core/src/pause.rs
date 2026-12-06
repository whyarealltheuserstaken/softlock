//! Pause-background-apps policy, journal format, and exclusion rules.
//!
//! Pure logic only — no OS calls. The Windows service feeds live process
//! snapshots into these helpers, journals each pause before touching the
//! target process, and checks PID + start time before resuming.

use serde::{Deserialize, Serialize};

use crate::config::PauseMode;

/// Maximum number of configured pause entries (matches `UserConfig::check`).
pub const MAX_PAUSED_APPS: usize = 32;

/// Why a running process cannot be paused or suggested for pausing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseSkipReason {
    ProductProcess,
    SystemRoot,
    CriticalOrProtected,
    SecurityProduct,
    OtherSessionOrUser,
    Elevated,
    ForegroundTree,
    RequesterTree,
    CallRecordingOrRemote,
    PidReused,
}

impl PauseSkipReason {
    /// Plain-language explanation shown in the picker and post-unlock summary.
    pub const fn description(self) -> &'static str {
        match self {
            Self::ProductProcess => "part of the lock service",
            Self::SystemRoot => "Windows system process",
            Self::CriticalOrProtected => "critical or protected system process",
            Self::SecurityProduct => "registered security product",
            Self::OtherSessionOrUser => "belongs to another user or session",
            Self::Elevated => "running with administrator rights",
            Self::ForegroundTree => "active foreground app when locked",
            Self::RequesterTree => "requested the lock",
            Self::CallRecordingOrRemote => "call, recording, or remote-control app",
            Self::PidReused => "process exited and its ID was reused",
        }
    }
}

/// Snapshot of a running process fed into the pause policy evaluator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessSnapshot {
    pub pid: u32,
    pub parent_pid: u32,
    pub start_time_100ns: u64,
    pub image_path: String,
    pub display_name: String,
    pub session_id: u32,
    pub owner_matches: bool,
    pub elevated: bool,
    pub is_product_process: bool,
    pub is_system_root: bool,
    pub is_critical_or_protected: bool,
    pub is_security_product: bool,
}

/// Process-tree context captured at lock time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PauseContext {
    pub owner_session: u32,
    pub foreground_tree_pids: Vec<u32>,
    pub requester_tree_pids: Vec<u32>,
}

/// One durable pause journal entry written and flushed BEFORE touching the process.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PauseJournalEntry {
    pub pid: u32,
    pub start_time_100ns: u64,
    pub image_path: String,
    pub mode: PauseMode,
    pub prev_eco_qos: bool,
    pub prev_priority_class: u32,
}

/// Crash-safe pause journal persisted by the Service.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PauseJournal {
    pub entries: Vec<PauseJournalEntry>,
}

impl PauseJournal {
    pub fn record(&mut self, entry: PauseJournalEntry) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.pid == entry.pid && e.start_time_100ns == entry.start_time_100ns)
        {
            *existing = entry;
        } else {
            self.entries.push(entry);
        }
    }

    pub fn remove(&mut self, pid: u32, start_time_100ns: u64) {
        self.entries
            .retain(|e| !(e.pid == pid && e.start_time_100ns == start_time_100ns));
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

/// Candidate app returned by `ListRunningApps`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunningAppCandidate {
    pub path: String,
    pub name: String,
    pub suggested: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_reason: Option<PauseSkipReason>,
}

/// Skipped app entry included in `PauseSummary`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PauseSkipEntry {
    pub path: String,
    pub reason: PauseSkipReason,
}

/// Summary emitted after unlock listing paused apps, skipped apps, and resume failures.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PauseSummary {
    pub paused: Vec<String>,
    pub skipped: Vec<PauseSkipEntry>,
    pub resume_failures: Vec<String>,
}

/// Known call, recording, and remote-control executables excluded from
/// `ListRunningApps` suggestions.
const CALL_RECORDING_REMOTE_EXES: &[&str] = &[
    "zoom.exe",
    "teams.exe",
    "ms-teams.exe",
    "obs64.exe",
    "obs32.exe",
    "anydesk.exe",
    "teamviewer.exe",
    "parsec.exe",
    "parsecd.exe",
    "mstsc.exe",
    "rustdesk.exe",
    "chrome_remote_desktop_host.exe",
    "webex.exe",
    "slack.exe",
    "facetime",
];

pub fn is_call_recording_or_remote(image_path: &str) -> bool {
    let base = image_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(image_path)
        .to_ascii_lowercase();
    CALL_RECORDING_REMOTE_EXES.contains(&base.as_str())
}

/// Checks whether a configured pause target is allowed to be paused.
///
/// Never pauses (whatever the config says): product processes, `%SystemRoot%`,
/// critical/protected processes, Security Center products, processes outside
/// the owner's session or not owned by the owner, elevated processes, and the
/// protected foreground / requester process trees.
pub fn evaluate_pause_target(
    proc: &ProcessSnapshot,
    ctx: &PauseContext,
) -> Result<(), PauseSkipReason> {
    if proc.is_product_process {
        return Err(PauseSkipReason::ProductProcess);
    }
    if proc.is_system_root {
        return Err(PauseSkipReason::SystemRoot);
    }
    if proc.is_critical_or_protected {
        return Err(PauseSkipReason::CriticalOrProtected);
    }
    if proc.is_security_product {
        return Err(PauseSkipReason::SecurityProduct);
    }
    if proc.session_id != ctx.owner_session || !proc.owner_matches {
        return Err(PauseSkipReason::OtherSessionOrUser);
    }
    if proc.elevated {
        return Err(PauseSkipReason::Elevated);
    }
    if ctx.foreground_tree_pids.contains(&proc.pid) {
        return Err(PauseSkipReason::ForegroundTree);
    }
    if ctx.requester_tree_pids.contains(&proc.pid) {
        return Err(PauseSkipReason::RequesterTree);
    }
    Ok(())
}

/// Builds the `ListRunningApps` response from a live process snapshot.
/// Suggestions exclude the foreground app, denylisted apps, and call,
/// recording, and remote-control apps.
pub fn list_running_app_candidates(
    processes: &[ProcessSnapshot],
    ctx: &PauseContext,
) -> Vec<RunningAppCandidate> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for proc in processes {
        if proc.image_path.is_empty() {
            continue;
        }
        let key = proc.image_path.to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        let name = if proc.display_name.is_empty() {
            proc.image_path
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(&proc.image_path)
                .to_string()
        } else {
            proc.display_name.clone()
        };
        let reason = match evaluate_pause_target(proc, ctx) {
            Ok(()) if is_call_recording_or_remote(&proc.image_path) => {
                Some(PauseSkipReason::CallRecordingOrRemote)
            }
            Ok(()) => None,
            Err(r) => Some(r),
        };
        out.push(RunningAppCandidate {
            path: proc.image_path.clone(),
            name,
            suggested: reason.is_none(),
            skip_reason: reason,
        });
    }
    out
}

/// Verifies PID + start time before resuming a journaled process so a reused
/// PID belonging to a newer process is never touched.
pub fn matches_journaled_process(
    entry: &PauseJournalEntry,
    live_pid: u32,
    live_start_time_100ns: u64,
) -> bool {
    entry.pid == live_pid && entry.start_time_100ns == live_start_time_100ns
}

/// Collects a process and all its ancestors/descendants in `processes` so the
/// foreground app's tree and lock requester's tree are never paused.
pub fn collect_process_tree(root_pid: u32, processes: &[ProcessSnapshot]) -> Vec<u32> {
    let mut tree = Vec::new();
    if root_pid == 0 {
        return tree;
    }
    tree.push(root_pid);
    // Descendants
    let mut i = 0;
    while i < tree.len() {
        let current = tree[i];
        for proc in processes {
            if proc.parent_pid == current && !tree.contains(&proc.pid) {
                tree.push(proc.pid);
            }
        }
        i += 1;
    }
    tree
}
