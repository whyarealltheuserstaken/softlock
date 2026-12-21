# R8 Implementation Log · Track A (SL-02 C3) & Track B (B-03B.1)

- **Timestamp:** 2026-12-13T16:23:00-08:00 (America/Los_Angeles)
- **Actor / Role:** Neon (primary implementation owner)
- **Status:** `IMPLEMENTED` / `UNDER REVIEW` (not self-approved, not merged, not installed, not physically qualified)

---

## 1. Track A — Engineering (`SL-02 C3`: D-50, D-51, D-52, D-13)

- **PR:** [#130](https://github.com/whyarealltheuserstaken/softlock/pull/130) (`codex/neon-sl01-followup` → `codex/r4-qa-sl01` `3d8d3cb6cb8040fd54e2d900c0d3c4c53c2b3d90`)
- **Previous reviewed head → New immutable head:** `60aed8ce2aea01d762b4fe38f4d4e4a2c86a6eb3` → **`456c7456683737ca0a30b73a189d64880d17c99a`**

### Source Changes (`456c745`)
- **D-50 (`owner.rs`):**
  - `save_settings_with` and `set_update_settings_with` now check BOTH post-write revision progression (`after_revision == revision.saturating_add(1)`) AND intended field equality (`effective.parsed() == &next` / requested `channel` & `auto_check`). Any intervening write or divergence returns an explicit conflict/concurrency error instead of false `Ok`.
  - Public `set_update_settings` propagates `Ok(verified)` directly via `updater::set_channel_state` and propagates `Err(reason)` / `locked()` as explicit `UpdateStateDto { status: "error", error: Some(reason) }` — never silently falling back to `Stable/true` defaults.
  - Added permanent Rust unit test `d50_intervening_write_between_applied_and_readback_returns_conflict`.
- **D-51 (`bridge.ts`, `App.svelte`, `e2e/outcomes.spec.ts`):**
  - `TauriBridge::saveSettings` and `confirmSensitiveChange` sync `this.view.update` (`channel`, `autoCheck`) from `appliedSettings.updates` so displayed update controls and effective settings never diverge even on external readbacks.
  - Validated `valid()` (session/generation guard) at the entry of every queued `enqueueWrite` task to invalidate queued intents across session changes.
  - `TauriBridge::applyUpdate` surfaces explicit `status === "error"` without overwriting effective `settings.updates`, and `App.svelte` `changeAutoCheck` / `changeChannel` snap the native DOM control back to `view.update` on rejected preference writes.
  - Added permanent D-51 Playwright test in `e2e/outcomes.spec.ts`.
- **D-52 (`rustfmt`):** Ran `cargo fmt --all` and verified `cargo fmt --all -- --check` exits 0.

### Verification (Track A @ `456c745`)
- `cargo fmt --all -- --check`: **PASS** (exit 0).
- `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read`: **29/29 PASS** (0.04s).
- Astra `writer.py` (`r7_writer.rs` against real in-process `Authority`): **3/3 PASS** (`competing_write`, `confirmation_pair`, `real_orders`, 0.02s).
- Astra `fifo.mjs`: `save→pref`, `pref→save`, and `external→save` all output `displayed: false, effective: false, next: false`.
- `npm.cmd run check` (0 errors), `npm.cmd run build` (PASS), `npm.cmd run test:e2e -- --workers=1` (34/34 PASS across full suite + `outcomes.spec.ts` 6/6 PASS).
- GitHub CI on `456c745`: [Windows hardware suite](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49184087001) (PASS), [CI](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49184086923) (in progress), [Universal](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49184086927) (in progress), [OS lock fail-closed](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49184086917) (in progress).
- **Separately tracked (not claimed resolved):** `D-14`, `D-38`, `D-47`.

---

## 2. Track B — Apple HIG Production UI (`B-03B.1`: D-1 family & D-53)

- **PR:** [#132](https://github.com/whyarealltheuserstaken/softlock/pull/132) (`codex/neon-b03b` → `codex/r6-b03b` `e6116e07f55c058f2dcd6ffcc41b0b86aa2959db`)
- **Previous reviewed head → New code commit:** `27c8eb67de3b8172bc12132e0c950e3ceae219d5` → **`46665f5c03d7ac8630d9aff4cceeed9b07736712`**

### Source Changes (`46665f5`)
- **D-1 family (`bridge.ts`, `App.svelte`):**
  - `failClosed()` now sets `state: "Unknown"`, `serviceRunning: false`, `locked: true` (retaining conservative disabled controls), `editing: false`, `serviceVersion: null`, `lastSelfCheckUtcMs: null`.
  - `statusLine(view)` returns `"SoftLock status unknown"` whenever `!view.serviceRunning || view.state === "Unknown"`, and only returns `"SoftLock is on"` when `view.serviceRunning && view.state === "Locked"`.
  - `App.svelte` `statusTone` only uses `"good"` (green) on confirmed authoritative protection (`serviceRunning && state === "Locked"`), `"warn"` on unknown/unavailable, and `"accent"` on unlocked; unknown banner explains `"Service unavailable. Protection status is unknown; settings are disabled until the service reconnects."`.
- **D-53 (`vite.config.ts`, `src/vite-env.d.ts`, `bridge.ts`, `App.svelte`):**
  - Injected real built package version (`__APP_VERSION__` from `src-tauri/tauri.conf.json`, `"0.1.11"`) at build time.
  - Created `tauriInitialView()` for `TauriBridge` with zero fixture leakage (`runningApps: []`, `serviceVersion: null`, `lastSelfCheckUtcMs: null`, `currentVersion: ""`, `state: "Unknown"`).
  - `TauriBridge::apply()` clears stale `serviceVersion` and `lastSelfCheckUtcMs` on disconnect (`!dto.service_running`) or `null` payload.
  - About & Updates display `effectiveAppVersion` (`0.1.11` from build metadata or live `update_state`, `"Unavailable"` if absent) and `effectiveServiceVersion` (`"Unavailable"` when service is not running or version is null).
- **Tests (`e2e/b03b.spec.ts`, `e2e/smoke.spec.ts`):** Added real `TauriBridge` offline/disconnected E2E test for D-1 & D-53 and updated `smoke.spec.ts` pipe-error test to assert `"status unknown"` instead of the old D-1 `"is on"` bug.

### Verification (Track B @ `46665f5`)
- `npm.cmd run check`: 0 errors; `npm.cmd run build`: PASS (`dist/assets/index-CO1lsGRU.js`).
- `npm.cmd run test:e2e -- --workers=1`: **32/32 PASS (25.9s)**.
- Astra verbatim `r7.mjs` probe: `SoftLock status unknown` / `Service not running`, `Application version: 0.1.11`, `Background service version: Unavailable`, `License: Apache 2.0`, single alert live region, D-49 resize focus to `Menu`.
- `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**.

---

## 3. DEVELOPMENT ONLY Custom-Protocol Build Manifest (`46665f5`)

- **Classification:** **DEVELOPMENT ONLY** (embedded production `dist/` assets via `--features custom-protocol`; unsigned dev binary for visual evaluation only — NOT installed over production `v0.1.11`, NOT physically qualified, NOT released).
- **Command:** `npm.cmd run build` (from `crates/softlock-app`) followed by `cargo build --locked -p softlock-app --features custom-protocol`.
- **Embedded JS asset:** `dist/assets/index-CO1lsGRU.js` (144.98 kB).
- **`Cargo.lock` SHA-256:** `F197B708E6AFC494321F850F5799CD806888810FDD43AB4E757221715794AE93`

| Artifact | Size (bytes) | SHA-256 | Signature |
|---|---:|---|---|
| `target\debug\softlock-app.exe` | 16,403,456 | `F077F44E8B9FE1C7A11A33D4BEFE34CA22BC65EF4C741D4D5256C90CE072FCE2` | Unsigned (dev, `custom-protocol`) |

- **Limitations & Next Gate:** Disposable service-free native WebView2 launch capture remains to be verified in an isolated lab; do not install on a working desktop. Once Astra accepts PR #130 (`456c745`) and PR #132 (this branch), proceed to the ancestry-preserving combined development branch resolving `App.svelte` jointly.
