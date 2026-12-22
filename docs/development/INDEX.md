> PQ020 · 22 Dec 2026. Owner permitted physical qualification only on the designated test machine. Independent unsigned package review PASS WITH CONCERNS. Read docs/testing/RC020/Preflight.md before continuing. Pre-install hold for recovery verification and administrator access. No physical cycle, reboot, merge or release. Earlier authorization statements superseded only for that test machine.

> 2026-12-22 14:14 PST · Packaging only completed. Unsigned 0.2.0 candidate 91239ab on draft #137 descends from #136. Both 6/6 hosted workflows successful at final attempt. RC020-01 restore drill failure retained after retry. See docs/testing/RC020/README.md for hashes, signing and future qualification. Active development closed. Physical hold and installation, merge and publication restrictions unchanged.

> 2026-12-22 · ACTIVE DEVELOPMENT CLOSED · RELEASE HOLD · Draft #136 to main. Frozen source 30a1499, Neon RC-VERIFY PASS WITH CONCERNS for hosted CI only. No active implementation. Physical qualification blocked by owner. No install, merge, tag or publication. Read docs/RELEASE_HOLD.md from repository root first. Earlier status and assignments are historical.

> Closure update 16:28 PST · #135 30a1499 all six hosted workflows passed. D-38 hosted fixture passed, D-47 hosted 41–103 ms, D-61 hosted journal passed. See docs/testing/Closure/README.md. RC-VERIFY and physical qualification remain open. No installation approval.

> Release closure · 21 Dec 2026. Draft #135 codex/closure-rehearsal 30a1499f7907cf407a3cfda0253cfc26876d97bf. Local unsigned rehearsal MSI verified. No acceptance, personal installation, main or publication. Owner directs hosted CI only. Physical tests blocked. 130/132/133 accepted with concerns. 134 D-14 first migration required changes, implemented at 9adc6b6 awaiting independent review. D-56/57 author tests green. D-39/60 retested. D-38/47/61 require qualification disposition. Earlier entries historical. [Review](reviews/Closure.md) · [Log and next action](logs/Closure.md)

> R11-C2 · 21 Dec 2026 · Freeze. 130 accepted with concerns. 134 D-14 confirmed, D-60 verified, D-61 journal blocked. 132 D-56 and 133 D-57 require changes. D-39 UI fixture failure. No combined SHA, MSI, personal use or release. Earlier summaries historical. [Neon](assignments/R11-C3.md) · [Review and log](logs/R11-C2-review.md)

> R11-C1 · 16 December 2026 · Freeze. #130 201f8ca PASS WITH CONCERNS D-59 development only. #132 4207dbe D-56, #133 286b8f4 D-57, #134 06aca17 D-14 and new D-60 REQUIRED CHANGES. D-38 candidate pass, D-47 open. No combined build, personal or public approval. Prior gates remain. [Neon](assignments/R11-C2.md) · [Review and log](logs/R11-C1-review.md)

> R11 · 16 Dec 2026 · Feature freeze. #130 d30303c D-59 partial, #132 7031066 D-56 reopened, #133 886c31f D-57 reopened. All REQUIRED CHANGES. D-55 verified, D-58 loaded draft verified. D-14 reproduced and bounded storage approved. Neon assigned R11-C1. No combined SHA, MSI, personal use or release. Older summaries historical. [Assignment](assignments/R11.md) · [Log and reviews](logs/R11-01.md)

> **R10 · 14 Dec 2026 · Current** — [Neon corrections](assignments/R10.md) · [Qualification](../testing/R10/ALPHA.md) · [Evidence](../testing/R10/README.md). #130 276a7c8, #132 eb9b961 and #133 053cdba REQUIRED CHANGES. Service-free visual review only. No combined candidate, private alpha or release. Prior intake historical.

> **R9 · 13 Dec 2026 · Current** — [Neon corrections](assignments/R9.md) and [B-03C authorized](assignments/B-03C.md) · [Evidence](../testing/R9/README.md). #130 4c6e823 and #132 a5196b9 REQUIRED CHANGES. Combined merge held. UI-only viewer tested. No physical or release approval. Earlier intake historical.

> **R8 · 13 Dec 2026 · Current** — [Neon correction and integration gates](assignments/R8.md) · [Evidence](../testing/R8/README.md). #130 456c745 and #132 eb12b5b REQUIRED CHANGES despite green workflows. UI-only Windows viewer tested. No combined build or release. Prior intake historical.

> **R7 · 13 Dec 2026 · Current** — [Neon C3 and B-03B.1](assignments/R7.md) · [Evidence](../testing/R7/README.md). #130 60aed8c and #132 27c8eb6 REQUIRED CHANGES. Separate UI-only visual review available. App.svelte conflict, no combined branch or release. Prior intake below historical.

> **R6-C1 · 13 Dec 2026 · Current** — [Neon assignment](assignments/B-03B.md) · [matrix](R6-MATRIX.md). #131 91663cd PASS WITH CONCERNS for static mount on codex/r6-b03b. #130 6514c31 REQUIRED CHANGES on D-13. Neon owns production App.svelte exclusively for B-03B. Neon must address D-48 error duplication and D-49 resize focus in B-03B. Engineering continues separately. No combined build, physical qualification or release. Earlier snapshots below are historical.

> **R6 · [Neon owns corrections](assignments/R6-Neon.md). SL-01 D-39 verified in test scope. SL-01 overall blocked. SL-01B and bounded SL-02 implemented with required changes on [130](reviews/PR130-01.md). Service-side SL-02 and SL-03–08 and SL-12 remain queued. B-01/02 isolated only. B-03A implemented with required changes on [131](reviews/PR131-01.md). B-03B real production mount next, conditional per slice. No new release. Earlier status rows below are superseded.**

# R5 implementation register
From a fresh clone run git fetch origin --tags, git rev-parse v0.1.11^{commit} (quote the revision in PowerShell), git merge-base --is-ancestor 05dfb699e53a58efcfe9742944f1c212a36babc6 origin/codex/r4-integration and git log --oneline origin/main..origin/codex/r4-integration. Require exit 0, the two shipped commits in PROJECT_STATE.md and reviewed descendants only. Create an isolated codex/<task> branch from that reviewed tip. Stop on mismatch. No merge into main.
Neon owns implementation. Codex owns independent verification. [Starting prompt](../HANDOFF.md) and [defects](R5-MATRIX.md) govern current scope. Packet history records earlier approvals. Read AGENTS.md first. Report via RECORDS.md. [Defect index](../KNOWN_ISSUES.md). Each packet below inherits this register, baseline and independent review requirement.
|Task|Owner|Status|Implemented|Verified|Physical|Release|
|---|---|---|---|---|---|---|
|[SL-01](assignments/SL-01.md)|Neon follow-up|BLOCKED|Candidate|Partial|Pending|No|
|[B-01](assignments/B-01.md)|UI → Neon|Independently verified|Yes|Isolated|Pending|No|
|[B-02](assignments/B-02.md)|UI → Neon|Independently verified|Yes|Isolated|Pending|No|
|[SL-01B](assignments/SL-01B.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-02](assignments/SL-02.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-03](assignments/SL-03.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-04](assignments/SL-04.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-05](assignments/SL-05.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-06](assignments/SL-06.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-07](assignments/SL-07.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-08](assignments/SL-08.md)|Neon queue|Not started|No|No|Pending|No|
|[SL-12](assignments/SL-12.md)|Neon queue|Not started|No|No|Pending|No|
|[B-03](assignments/B-03.md)|Neon queue|Not started|No|No|Pending|No|

SL-01 owns native app and current UI, no wire or policy changes. UI owns new isolated review directory and dedicated tests only. SL-01B can start from the verified QA tip on its own review branch. SL-02 persistence fixtures, SL-05 restoration models, SL-06 contrast vectors and SL-07 MSI inventory can be prepared independently. Reserve shared authority and host files in sequence per R3 Plan. SL-03/04 depend on policy review and SL-08 on effect evidence.
B-03 supersedes all-at-once gate. First isolate shared controls and static About after UI review and verified build identity. Then shell and navigation with draft/focus preservation. Home and tray require SL-01 and verified eligibility, not unrelated installer work. Settings wait for 02, setup for 01B/03/04, appearance for 06, recovery for 05/12. Every slice must preserve auth and pass independent review.


## Traceability
- SL-01 · D-1/2/4/7/20/28/31/32/36 · codex/sl01-native 33aebad and codex/sl01-ui 2c5333a · combined 98577aa · [review 1](reviews/SL-01-01.md) · [UI log](logs/SL-01-ui.md). Distinguish display changes from separate persistence and authorization defects.
- B-01 · D-33 · 46940f3 → 7f1778b → 4de106f · [review 1](reviews/B-01-01.md) · [review 2](reviews/B-01-02.md).
- B-02 · D-34/35 · 7f1778b → 9509490 → 4de106f · [round 1](reviews/B-02-01.md) · [round 2](reviews/B-02-02.md) · [round 3](reviews/B-02-03.md) · [component inventory](../../crates/softlock-app/review/README.md). Integrated isolated kit via 4cde92f. No production imports.
- [Tests T1–T7](../testing/README.md) · [UI handoff](logs/B-01-02.md). No PR or release yet. Retain superseded rounds.

- SL-01 correction D-36 · 08bd758 · candidate 3d8d3cb · [round 2](reviews/SL-01-02.md) · BLOCKED D-38/39 and downstream Windows proof. Native logs on [candidate](https://github.com/whyarealltheuserstaken/softlock/tree/3d8d3cb6cb8040fd54e2d900c0d3c4c53c2b3d90/docs/development/logs).
- B-02 D-37 · 5a5f609 · [round 4](reviews/B-02-04.md). Isolated kit accepted through 1f7cc04.


## R5 execution order
No new candidate awaiting initial review, ongoing Neon implementation, physically qualified assignment or new release at intake. Prior completed reviews remain historical. [Independent reruns](../testing/R5.md). All task IDs link above.
1. Neon engineering line 3d8d3cb → D-39 test isolation and D-38 environment qualification → SL-01B D-8 → SL-02 D-13 adapter-only. Keep these changes separate. SL-01 stays blocked until missing native and physical acceptance evidence. Do not transfer unresolved policy work into a UI task.
2. Neon UI line current integration → B-03A primitives and static content, shell and keyboard support. No work in shared App, Wizard, bridge, native owner or strings until the relevant handoff. Review separately.
3. Existing SL-03–08 and SL-12 packets are queued. SL-06 readability vectors, SL-07 inventory and SL-05 fault models do not share files with the first two tracks. D4 decisions precede consequential changes. Service authority and host session changes require exclusive ownership. No other implementation owner currently assigned.
