> 2026-12-22 · ACTIVE DEVELOPMENT CLOSED · RELEASE HOLD · Draft #136 to main. Frozen source 30a1499, Neon RC-VERIFY PASS WITH CONCERNS for hosted CI only. No active implementation. Physical qualification blocked by owner. No install, merge, tag or publication. Read docs/RELEASE_HOLD.md from repository root first. Earlier status and assignments are historical.

> Closure update 16:28 PST · #135 30a1499 all six hosted workflows passed. D-38 hosted fixture passed, D-47 hosted 41–103 ms, D-61 hosted journal passed. See docs/testing/Closure/README.md. RC-VERIFY and physical qualification remain open. No installation approval.

> Release closure · 21 Dec 2026. Draft #135 codex/closure-rehearsal 30a1499f7907cf407a3cfda0253cfc26876d97bf. Local unsigned rehearsal MSI verified. No acceptance, personal installation, main or publication. Owner directs hosted CI only. Physical tests blocked. 130/132/133 accepted with concerns. 134 D-14 first migration required changes, implemented at 9adc6b6 awaiting independent review. D-56/57 author tests green. D-39/60 retested. D-38/47/61 require qualification disposition. Earlier entries historical. [Review](development/reviews/Closure.md) · [Log and next action](development/logs/Closure.md)

> R11-C2 · 21 Dec 2026 · Freeze. 130 accepted with concerns. 134 D-14 confirmed, D-60 verified, D-61 journal blocked. 132 D-56 and 133 D-57 require changes. D-39 UI fixture failure. No combined SHA, MSI, personal use or release. Earlier summaries historical. [Neon](development/assignments/R11-C3.md) · [Review and log](development/logs/R11-C2-review.md)

> R11-C1 · 16 December 2026 · Freeze. #130 201f8ca PASS WITH CONCERNS D-59 development only. #132 4207dbe D-56, #133 286b8f4 D-57, #134 06aca17 D-14 and new D-60 REQUIRED CHANGES. D-38 candidate pass, D-47 open. No combined build, personal or public approval. Prior gates remain. [Neon](development/assignments/R11-C2.md) · [Review and log](development/logs/R11-C1-review.md)

> R11 · 16 Dec 2026 · Feature freeze. #130 d30303c D-59 partial, #132 7031066 D-56 reopened, #133 886c31f D-57 reopened. All REQUIRED CHANGES. D-55 verified, D-58 loaded draft verified. D-14 reproduced and bounded storage approved. Neon assigned R11-C1. No combined SHA, MSI, personal use or release. Older summaries historical. [Assignment](development/assignments/R11.md) · [Log and reviews](development/logs/R11-01.md)

> **R10 · 14 Dec 2026 · Current** — [Neon corrections](development/assignments/R10.md) · [Qualification](testing/R10/ALPHA.md) · [Evidence](testing/R10/README.md). #130 276a7c8, #132 eb9b961 and #133 053cdba REQUIRED CHANGES. Service-free visual review only. No combined candidate, private alpha or release. Prior intake historical.

> **R9 · 13 Dec 2026 · Current** — [Neon corrections](development/assignments/R9.md) and [B-03C authorized](development/assignments/B-03C.md) · [Evidence](testing/R9/README.md). #130 4c6e823 and #132 a5196b9 REQUIRED CHANGES. Combined merge held. UI-only viewer tested. No physical or release approval. Earlier intake historical.

> **R8 · 13 Dec 2026 · Current** — [Neon correction and integration gates](development/assignments/R8.md) · [Evidence](testing/R8/README.md). #130 456c745 and #132 eb12b5b REQUIRED CHANGES despite green workflows. UI-only Windows viewer tested. No combined build or release. Prior intake historical.

> **R7 · 13 Dec 2026 · Current** — [Neon C3 and B-03B.1](development/assignments/R7.md) · [Evidence](testing/R7/README.md). #130 60aed8c and #132 27c8eb6 REQUIRED CHANGES. Separate UI-only visual review available. App.svelte conflict, no combined branch or release. Prior intake below historical.

> **R6-C1 · 13 Dec 2026 · Current** — [Neon assignment](development/assignments/B-03B.md) · [matrix](development/R6-MATRIX.md). #131 91663cd PASS WITH CONCERNS for static mount on codex/r6-b03b. #130 6514c31 REQUIRED CHANGES on D-13. Neon owns production App.svelte exclusively for B-03B. Engineering continues separately. No combined build, physical qualification or release. Earlier snapshots below are historical.

> **R6 · After AGENTS.md read PROJECT_STATE.md and [current continuation packet](development/assignments/R6-Neon.md). The R5 prompt is historical.**

# Start here
1. Read [agent rules](../AGENTS.md), [current truth](PROJECT_STATE.md), [resume instructions](HANDOFF.md), [active work](development/INDEX.md) and only your packet.
2. Use [contributing](../CONTRIBUTING.md) for build and architecture, [spec](SPEC.md) for product constraints, [service](SERVICE.md) and [recovery](RECOVERY.md) for boundaries. Keep [release procedure](RELEASING.md), USER_GUIDE.md, platform tickets and findings as specialist references.
3. [Issues](KNOWN_ISSUES.md), [decisions](DECISIONS.md), [records](development/RECORDS.md), [qualification](testing/Windows.md) govern status. Shipped code and measured evidence outrank proposals.
4. [R3 design and HIG translation](audits/R3/Design.md), [flows](audits/R3/Flows.md), [proposed contracts](audits/R3/Contracts.md), [prototype](audits/R3/Prototype.html) and [plan](audits/R3/Plan.md) are portable references. Open HTML locally. [R1](audits/R1/Audit.md) and [R2](audits/R2/Audit.md) are historical. Archived scope, paths and approvals are superseded by this branch.

## R5
Continue with [Neon's single prompt](HANDOFF.md). Use [current matrix](development/R5-MATRIX.md) and [fresh reproductions](testing/R5.md) before opening historical evidence. R1 and R2 interactive studies remain in audits/R1/Studies.html and audits/R2/Studies.html. Live design source is [review](../crates/softlock-app/review/README.md).
