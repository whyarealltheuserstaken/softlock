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

## R6 handoff status (2026-12-13)
- **Engineering candidate (UNDER REVIEW):** `codex/neon-sl01-followup` @ `85e2417` (draft PR [#130](https://github.com/whyarealltheuserstaken/softlock/pull/130) → `codex/r4-qa-sl01`) covering D-39 (`0e2d1de`), D-8 (`5a3ebc8`), and D-13 (`85e2417`). See [SL-01-r6](development/logs/SL-01-r6.md).
- **UI candidate (UNDER REVIEW):** `codex/neon-b03a` @ `9b0d921` (draft PR → `codex/r4-integration`) covering B-03A production-safe Apple HIG primitives, responsive shell, About/Home/Settings views, and boundary/contrast/axe tests. See [B-03A-r6](development/logs/B-03A-r6.md).
- **Next after independent review:** Complete D-38 on a symlink-capable Windows runner, land approved SL-01B/SL-02/B-03A slices, then mount B-03 static/shell slices into `App.svelte` under exclusive ownership and continue queued SL-02 (D-14) / SL-03–08 / SL-12 packets.
