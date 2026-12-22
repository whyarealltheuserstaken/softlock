> PQ020 · 22 Dec 2026. Owner permitted physical qualification only on the designated test machine. Independent unsigned package review PASS WITH CONCERNS. Read docs/testing/RC020/Preflight.md before continuing. Pre-install hold for recovery verification and administrator access. No physical cycle, reboot, merge or release. Earlier authorization statements superseded only for that test machine.

> 2026-12-22 14:14 PST · Packaging only completed. Unsigned 0.2.0 candidate 91239ab on draft #137 descends from #136. Both 6/6 hosted workflows successful at final attempt. RC020-01 restore drill failure retained after retry. See docs/testing/RC020/README.md for hashes, signing and future qualification. Active development closed. Physical hold and installation, merge and publication restrictions unchanged.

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

> **R6-C1 · 13 Dec 2026 · Current** — [Neon assignment](development/assignments/B-03B.md) · [matrix](development/R6-MATRIX.md). #131 91663cd PASS WITH CONCERNS for static mount on codex/r6-b03b. #130 6514c31 REQUIRED CHANGES on D-13. Neon owns production App.svelte exclusively for B-03B. Neon must address D-48 error duplication and D-49 resize focus in B-03B. Engineering continues separately. No combined build, physical qualification or release. Earlier snapshots below are historical.

> **R6 · [Use this single Neon prompt](development/assignments/R6-Neon.md). Continue PRs 130 and 131. Both require corrections before acceptance. [Current matrix](development/R6-MATRIX.md). Do not execute the historical R5 branch creation steps below.**

# R5 · Single continuation prompt for Neon
You are Neon, primary implementation owner for SoftLock, a Windows utility for protecting a live desktop while trusted automation continues. Codex owns product direction, integration coordination and independent review. Start coding after the checks below. Work in this repository. Read AGENTS.md first, then docs/START_HERE.md, PROJECT_STATE.md, this prompt, development/INDEX.md and the relevant packet. Keep this integration checkout available for docs while working on the separate engineering branch.

## Establish two working lines
Use fresh clones or equivalent isolated clean branches. Never rewrite a dirty checkout. In PowerShell from a new parent directory run

~~~powershell
$repo = 'https://github.com/whyarealltheuserstaken/softlock.git'
git clone --branch codex/r4-integration $repo softlock-ui
git clone --branch codex/r4-qa-sl01 $repo softlock-engineering
git -C softlock-ui rev-parse HEAD
git -C softlock-engineering rev-parse HEAD
git -C softlock-ui rev-parse 'v0.1.11^{commit}'
git -C softlock-ui merge-base --is-ancestor 172683ae34a7ed5d1a8b41b70cb98e822c752268 HEAD
if ($LASTEXITCODE) { throw 'Unexpected integration history' }
git -C softlock-ui diff --exit-code 172683a HEAD -- crates
if ($LASTEXITCODE) { throw 'Review intervening code changes' }
if ((git -C softlock-engineering rev-parse HEAD) -ne '3d8d3cb6cb8040fd54e2d900c0d3c4c53c2b3d90') { throw 'Reconcile candidate movement' }
foreach ($path in 'softlock-ui','softlock-engineering') {
  git -C $path status --short --branch
  git -C $path merge-base --is-ancestor 05dfb699e53a58efcfe9742944f1c212a36babc6 HEAD
  if ($LASTEXITCODE) { throw 'Missing release ancestry' }
}
git -C softlock-ui switch -c codex/neon-b03a
git -C softlock-engineering switch -c codex/neon-sl01-followup
~~~

Require clean status and the exact release SHA from PROJECT_STATE. Inspect intervening docs. If a tip advances, reconcile its diff before repeating prior work. Avoid main and the stale combined-check branch. Read the R5 packets from softlock-ui even during engineering work. Scope PRs to their parent branches. Preserve shipped history and QA commits. No direct integration merge, main change, production install or force push.

## Work now
1. Continue SL-01 in softlock-engineering. Keep the implementation. Reproduce D-39 using [R5 tests](testing/R5.md). Scope the timeout and simulated pause to one test invocation, including its spawned worker. Preserve the no-fallback assertion, restore state on panic and keep production code behavior unchanged. Require 20 consecutive two-thread and serial pairs plus full app suite on a disposable symlink-capable Windows runner for D-38. Never skip the symlink test or change workstation privileges. Capture native tray/status and verification evidence under SL-01. Keep unknown restrictive. No real secret or active lock on a normal computer.
2. In a separate commit reproduce D-8 and D-13 with the R5 harness from softlock-ui. Follow [SL-01B](development/assignments/SL-01B.md) for correct receipts and [SL-02](development/assignments/SL-02.md) for the bounded preference patch. Keep rejected setup open and editable when allowed. Only positive matching confirmation can advance. Leave schema and policy changes for approval. Submit separate diffs and tests.
3. In parallel in softlock-ui implement [B-03 first slice](development/assignments/B-03.md). Reuse the tested Svelte kit. Start with real shared primitives, shell, keyboard navigation, themes and read-only About, then isolated Home and settings layouts. Use the R3 design, flows and prototype. Do not ship stories, sample data, credentials or simulated commands. Preserve existing Windows actions and roll back individual slices independently. Keep shared files single-writer. Port stateful surfaces only at their specific gates.
4. Use [matrix](development/R5-MATRIX.md) to pick the next bounded task. Preserve View PIN, credential format, policy, authentication, authorized recovery and protection authority. No paid-feature expansion, installer rollout or destructive operation. Escalate consequential decisions in DECISIONS.md.
5. Before and after each slice record actual parent and candidate SHA, paths and rationale, red/green test commands, failures and limitations, sanitized captures, remaining risks, rollback and PR link in development/logs. Update the shared register via a companion docs commit on integration if the engineering branch lacks current docs. Return candidate IDs and the review checklist to Codex. Never self-approve or mark a simulated pass physically qualified. Follow development/RECORDS.md.
