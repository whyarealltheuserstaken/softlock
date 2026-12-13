# R4 implementation register
From a fresh clone run git fetch origin --tags, git rev-parse v0.1.11^{commit} (quote the revision in PowerShell), git merge-base --is-ancestor 05dfb699e53a58efcfe9742944f1c212a36babc6 origin/codex/r4-integration and git log --oneline origin/main..origin/codex/r4-integration. Require exit 0, the two shipped commits in PROJECT_STATE.md and reviewed descendants only. Create an isolated codex/<task> branch from that reviewed tip. Stop on mismatch. No merge into main.
R4 overrides planning-only headers for SL-01, B-01 and B-02 only. Read AGENTS.md first. Report via RECORDS.md. [Defect index](../KNOWN_ISSUES.md). Each packet below inherits this register, baseline and independent review requirement.
|Task|Owner|Status|Implemented|Verified|Physical|Release|
|---|---|---|---|---|---|---|
|[SL-01](assignments/SL-01.md)|Integrity|ASSIGNED|No|No|Pending|No|
|[B-01](assignments/B-01.md)|UI|ASSIGNED|No|No|Pending|No|
|[B-02](assignments/B-02.md)|UI|ASSIGNED|No|No|Pending|No|
|[SL-01B](assignments/SL-01B.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-02](assignments/SL-02.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-03](assignments/SL-03.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-04](assignments/SL-04.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-05](assignments/SL-05.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-06](assignments/SL-06.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-07](assignments/SL-07.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-08](assignments/SL-08.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[SL-12](assignments/SL-12.md)|Unassigned|DEFERRED|No|No|Pending|No|
|[B-03](assignments/B-03.md)|Unassigned|DEFERRED|No|No|Pending|No|

SL-01 owns native app and current UI, no wire or policy changes. UI owns new isolated review directory and dedicated tests only. SL-01B waits on app handoff. SL-02 persistence fixtures, SL-05 restoration models, SL-06 contrast vectors and SL-07 MSI inventory can be prepared independently. Reserve shared authority and host files in sequence per R3 Plan. SL-03/04 depend on policy review and SL-08 on effect evidence.
B-03 supersedes all-at-once gate. First isolate shared controls and static About after UI review and verified build identity. Then shell and navigation with draft/focus preservation. Home and tray require SL-01 and verified eligibility, not unrelated installer work. Settings wait for 02, setup for 01B/03/04, appearance for 06, recovery for 05/12. Every slice must preserve auth and pass independent review.
