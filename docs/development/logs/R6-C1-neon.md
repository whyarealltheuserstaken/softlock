# R6-C1 Implementation Log · PR #130 & PR #131 Required Corrections

- **Timestamp:** 2026-12-13T10:53:00-08:00 (America/Los_Angeles)
- **Actor / Role:** Neon (primary implementation owner)
- **Objective:** Resolve all `REQUIRED CHANGES` findings from Astra's independent reviews [PR130-01.md](../reviews/PR130-01.md) (`D-40`, `D-41`, `D-42`, `D-13`, `D-47` timing investigation) and [PR131-01.md](../reviews/PR131-01.md) (`D-43`, `D-44`, `D-45`, `D-46`, plus history-preserving reconciliation with `codex/r4-integration` `8f5f223`).
- **Status:** `IMPLEMENTED` / `UNDER REVIEW` (not self-approved; awaiting independent re-review by Astra/Codex before B-03B production mounting)

---

## 1. PR #130 — Engineering Corrections (`codex/neon-sl01-followup`)

- **Base:** `codex/r4-qa-sl01` @ `3d8d3cb6cb8040fd54e2d900c0d3c4c53c2b3d90`
- **Previous reviewed head:** `85e241734ec90fcfd2329d55c60f9dfc604daa98`
- **New immutable candidate head:** `6514c31db48099a7f0a214b520b665de82336566`
- **PR:** [#130](https://github.com/whyarealltheuserstaken/softlock/pull/130)
- **Preserved:** Independently verified D-39 correction (`0e2d1de`) untouched.

### Source Changes (`6514c31`)
- `crates/softlock-app/src/ipc/bridge.ts`:
  - **D-41:** `TauriBridge::saveSettings` and `confirmSensitiveChange` no longer overwrite `this.view.settings` or `this.view.configHotkey` when `outcome.applied === false`; rejected values never enter effective state.
  - **D-13:** Added `updatePrefGen` in `TauriBridge` (bumped in `applyUpdate`). `saveSettings` and `confirmSensitiveChange` capture `startUpdatePrefGen` before invoking `save_settings` and preserve newer confirmed `this.view.settings.updates` if an update preference mutation completed while the save was in-flight.
- `crates/softlock-app/src/App.svelte`:
  - **D-40:** Added `draftGen`, `latestFormSaveSeq`, `saveSuccessVisible`, `pinInputGen`, and `latestPinSeq`. `saveSettingsForm` and `approveSensitiveChange` now inspect the direct returned `OwnerView` (never global `bridge.current().settingsSaved`) and only clear `draftDirty` / replace `draft` when `seq === latestFormSaveSeq`, `res.settingsSaved && res.lastSaveOp?.kind === "succeeded"`, and `draftGen === submitDraftGen`. Any new edit increments `draftGen` and immediately clears `saveSuccessVisible`.
- `crates/softlock-app/src/Wizard.svelte`:
  - **D-42:** Added `onDestroy` sequence invalidation, `pinInputGen`, and `goStep()` navigation helper that invalidates `pinAttemptSeq` / `saveAttemptSeq`. Disabled `wizard-back`, `wizard-next`, and `wizard-pin-input` while `savePending` or `pinPending`. Typing new PIN input clears prior `pinSaved` and `pinError`. Synced `payload.updates = { ...view.settings.updates }` in `onCompleteWizard`.
- `crates/softlock-app/e2e/outcomes.spec.ts`:
  - Converted Astra's `race.mjs`, `rejection.mjs`, and `lifecycle.mjs` probes into deterministic Playwright regression tests (`D-40 & D-13`, `D-41`, `D-42`) exercising the real `TauriBridge` adapter.

### Red → Green Evidence (PR #130)
- `npm.cmd run check`: 0 errors; `npm.cmd run build`: PASS.
- `npm.cmd run test:e2e`: **33/33 PASS (15.0s)** (initial run caught `Wizard.svelte` `$effect` suppressing `pinError` on transport `failClosed`; fixed so failed transport still surfaces `pinError` while suppressing stale/invalid `pinSaved`, then 33/33 PASS).
- Astra verbatim probes against built `dist/` (`6514c31`):
  - `race.mjs`: `before: true, after: true, displayed: false, sent: false, afterNewer: true, afterOlder: true, errors: []`
  - `rejection.mjs`: `initialClock: true, rejectedClock: false, freshWizardClock: true, errors: []`
  - `lifecycle.mjs`: `backEnabled: false, canType: false, successAlongsideNewValue: false, errors: []`
  - `outcomes.mjs`: `autoCheckSent: false, rejectedWizardClosed: false, failedPinSaysSaved: false, errors: []` (exit 0)

### D-47 Windows CI Timing Investigation (`lock_host_idles_before_lock_and_arms_within_500ms`)
- Threshold **unchanged** (`500 ms` at `crates/softlock-lockhost/tests/service_session.rs:1267`); test not relaxed or suppressed.
- CI timing distribution comparison on `windows-2025` runners:
  - Run `49143946376` (`codex/neon-sl01-followup` @ `85e2417`): steady state `41 ms` across 15+ consecutive runs, with a single runner outlier of `571 ms` causing job `151175161248` to fail. Neither `softlock-service` nor `softlock-lockhost` was modified on PR #130.
  - Run `49144761782` (`codex/neon-b03a` @ `e94bbcb`): `40–41 ms` across all loops, passed.
  - Run `49149094843` (`codex/neon-sl01-followup` @ `6514c31`): triggered on push; pending completion.
- **Disposition:** D-47 remains tracked as an open Windows CI timing qualification item until matched-runner distribution confirms stability; D-38 remains blocked on non-admin workstation pending a disposable symlink-capable Windows runner; D-14 remains a separate service milestone.

---

## 2. PR #131 — Apple HIG UI Corrections (`codex/neon-b03a`)

- **Base:** `codex/r4-integration` @ `8f5f223a2e4cc1b04d57507bfd7e9639244f5376`
- **Previous reviewed head:** `e94bbcba06b33f032fb4df92dd8aa2fd14a45fdd`
- **Merge reconciliation commit:** `c431c7f2b3259279118bb74e4a79a98106bf0909` (ordinary history-preserving merge of `origin/codex/r4-integration` `8f5f223`, retaining Astra's authoritative R6 registers and review verdicts verbatim)
- **New immutable code candidate commit:** `cda61a4e8824a178b2d5e93d66ba6baa70b33b1f`
- **PR:** [#131](https://github.com/whyarealltheuserstaken/softlock/pull/131)

### Source Changes (`cda61a4`)
- **D-43 (`Prompt.svelte`, `AppShell.svelte`, `ProductionPreview.svelte`):** Added `close({ restoreFocus, onClosed })` on `Prompt.svelte`. `AppShell.navigateTo` closes the compact menu with `{ restoreFocus: false, onClosed: () => void focusHeading() }` so focus transfers cleanly to destination `<h1>` after the dialog `close` event, while Escape / Cancel still restore focus to the invoking button. Secondary navigation (`Review readiness`, `Recovery steps`) also transfers focus to destination `<h1>`.
- **D-44 (`Status.svelte`, `Banner.svelte`, `HomeView.svelte`):** Made `AppShell`'s `Status` the single polite live region (`role="status"`); `Banner` defaults to `live = false` (only `role="alert"` on new blocking errors). Deduplicated `HomeView` so `unknown`/`error`/`loading`/`conflict` states display ONE actionable explanation (no triplication) and disabled buttons with missing callbacks.
- **D-45 (`types.ts`, `SettingsLayout.svelte`, `ProductionPreview.svelte`, `b03a.test.mjs`):** Removed hardcoded `"14:08"`, `"2:08 PM"`, and `"Friday"` from `SettingsLayout.svelte`. Added injected `previewLabel`, `previewTime12`, `previewTime24`, `previewDate`, and nullable `preferredMethodLabel` (`"Return method unverified"` when absent/unknown). Added negative static boundary assertions and live tests for 12h, 24h, date-only, absent values, and non-Friday (`4:45 PM · Wednesday`).
- **D-46 (`AppShell.svelte`, `Navigation.svelte`):** Added `container-type: inline-size` on `.sl-shell-root` and switched responsive breakpoints to `@container (max-width: 59.9375em)` / `@container (max-width: 47.9375em)` plus `overflow-wrap: normal` on rail items so `720px–900px` at `200%` text scaling automatically adapts to compact `Menu` navigation with zero mid-word splitting or element overflow.

### Red → Green Evidence (PR #131)
- `npm.cmd run check`: 0 errors; `npm.cmd run build`: PASS.
- `review` `svelte-check`: 0 errors, 0 warnings; `node review/review.test.mjs`: `Component checks passed`.
- `CAPTURE_DIR=... node review/b03a.test.mjs`: PASS — 0 `review/` imports in `src/`, 0 sample/hardcoded preview strings in `src/ui/`, WCAG contrast PASS, D-43 compact focus `[ 'H1', 'About' ]` + secondary focus `[ 'H1', 'Readiness' ]` + Escape invoker restore PASS, D-44 1 occurrence of unknown guidance & 1 polite live region PASS, D-45 12h/24h/date-only/absent/unknown return method PASS, D-46 compact menu visible & 0 overflowing elements across `[719, 720, 800, 899, 900]` px at `200%` text + forced colors PASS.
- Astra verbatim `focus.mjs` probe: `compact About [ 'H1', 'About' ]`, `wide [ 'H1', 'Home' ]`, single unknown explanation, rail collapsed to compact `Menu` at `720px` + `200%` + forced colors.
- `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**.

## Rollback & Next Action
- **Rollback:** PR #130 reverts `6514c31`; PR #131 reverts `cda61a4` (production `App.svelte` remains untouched on PR #131).
- **Next:** Await Astra/Codex independent re-review of PR #130 (`6514c31`) and PR #131 (`cda61a4` + this log commit). Immediately upon acceptance of the relevant slices, proceed into **B-03B** production mounting into `App.svelte`.
