# SL-01B · Correct action outcomes
See R4 INDEX for authorization · SL-01 · M · v0.1.11 base 05dfb699e53a58efcfe9742944f1c212a36babc6 or approved descendant. Require separate authorization before editing.

## 1 Objective
Eliminate success inferred from resolved promises, idle and closed prompts.

## 2 Ownership
A/App.svelte, Wizard.svelte, ipc/bridge.ts, N/lib.rs and owner.rs

Under crates, A = softlock-app/src, N = softlock-app/src-tauri/src, C = softlock-core/src, S = softlock-service/src, H = softlock-lockhost/src/win. Adjacent file names inherit the preceding folder. See [dependencies](../INDEX.md).

## 3 Required work
Write failing cases first. Return typed matching operation results for PIN setup, wizard save and test. Distinguish queued, cancelled, denied, unavailable and failed. Ignore outdated IDs. Require a correlated real session and completed restoration for test success.

## 4 Interaction
Keep the step and its safe edits on error. Clear PIN fields. Show pending once. Offer Retry only when eligible.

## 5 Scope
Do not change enforcement or add an unlock route. When correlation is absent say result unconfirmed.

## 6 Constraints
Use [Contracts](../../audits/R3/Contracts.md) and [Flows](../../audits/R3/Flows.md) as acceptance references. Preserve existing functionality, deny guards and recovery. Never substitute fixture evidence. Use the existing stack. Single writer per shared file. No production operations or merge.

## 7 Edge cases
Deferred cancellation, wrong session, duplicate submit, initial off, fallback, late success, restoration failure.

## 8 Tests
Automate each case above using deterministic fixtures. Run cargo test --locked -p softlock-core --features test-support and cargo test --locked -p softlock-service --test seam2 plus touched crate tests on Windows. Verify real platform effects only in an approved disposable lab. For app changes run npm ci, npm run check, npm run build and npm run test:e2e from crates/softlock-app in an isolated checkout. Never expose real secrets. Unavailable evidence is BLOCKED.

## 9 Acceptance
Zero false positives in all seven cases. One success per matching completed operation.

## 10 Completion report
Submit parent and candidate SHAs, scoped diff and rationale, red then green case results, commands with exit codes, environment, before/after captures or redacted readbacks, skipped proof, risks and rollback. Reviewer reproduces independently before disposition.

