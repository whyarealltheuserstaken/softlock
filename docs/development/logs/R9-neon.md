# R9 Development Log — Neon (2026-12-13)

- **Authoritative intake**: `origin/codex/r4-integration` (`6ed461085158f020430de86ca2a650fda94a53c2`), `docs/development/assignments/R8.md`, `docs/development/reviews/PR130-04.md`, `docs/development/reviews/PR132-02.md`.
- **Implementer**: Neon. **Independent reviewer**: Codex / Astra.
- **No self-approval, no merge to `main`, no production install over `v0.1.11`, no live lock on working desktop.**

---

## Track A — Engineering C4 (PR #130 · `codex/neon-sl01-followup` → `codex/r4-qa-sl01`)

- **Parent commit**: `456c7456683737ca0a30b73a189d64880d17c99a`
- **Candidate commit**: `4c6e8233d29ad89259b74bb18fe9e5dc2f22b877`
- **Scope**: `D-51` delayed `update-state` telemetry events, `D-50` public-command error propagation, `D-54` bounded hotkey registration & compensation under `CONFIG_WRITE_LOCK`.

### Source changes
1. `crates/softlock-app/src-tauri/src/owner.rs`:
   - Added `save_settings_and_register_with(next, tx, confirm, register)` holding `CONFIG_WRITE_LOCK` across `GetConfig`, `PutConfig`, hotkey registration, bounded rollback `PutConfig` at exact `applied_revision = revision.saturating_add(1)` (never pairing a stale document with a newly fetched revision, reporting clean rollback vs `Conflict` vs transport error distinctly), and post-write `GetConfig` readback verification.
   - Added unit test `d54_hotkey_registration_refusal_compensates_only_at_exact_applied_revision` covering registration refusal + clean rollback, `Conflict` on rollback without retry, and transport disconnect on rollback.
2. `crates/softlock-app/src-tauri/src/lib.rs`:
   - Updated `set_update_channel` and `set_update_auto_check` to return explicit `UpdateStateDto { status: "error", error: Some(...) }` on invalid channel input or `spawn_blocking` worker join failure instead of returning ordinary cached `current_state`.
3. `crates/softlock-app/src/ipc/bridge.ts`:
   - Separated `applyUpdateTelemetry(dto)` (used by `update-state` events, `checkUpdates`, `installUpdate`, and initial `loadSettings` telemetry fetch — never mutates `settings.updates`, `update.channel`, `update.autoCheck`, or preference generations) from `applyUpdatePreferences(dto)` (used only by `setUpdateChannel` and `setUpdateAutoCheck`).
   - Synced `view.update.channel`/`autoCheck` from authoritative `get_settings` before applying initial telemetry, and bumped `updatePrefGen` on verified full/confirmation saves.
4. `crates/softlock-app/e2e/outcomes.spec.ts`:
   - Converted Astra's `events.mjs` and `invalidate.mjs` into permanent deterministic regression tests:
     - `D-51: delayed update-state event does not overwrite committed update preference or next save payload`
     - `D-51/D-13: queued update preference write is invalidated across Lock->Unlock session change`

### Verification evidence (on `4c6e8233d29ad89259b74bb18fe9e5dc2f22b877`)
- `cargo fmt --all -- --check`: **PASS** (exit 0)
- `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read`: **PASS** (`30 passed; 0 failed; 1 filtered out`, including `d54_hotkey_registration_refusal_compensates_only_at_exact_applied_revision`)
- `npm.cmd run check` (`svelte-check`): **PASS** (0 errors)
- `npm.cmd run build`: **PASS**
- `npm.cmd run test:e2e -- --workers=1`: **PASS** (`36 passed`)
- Astra `events.mjs` verbatim probe against built `dist/`: **PASS**
  - `save -> pref`: `{ displayed: false, effective: false, next: false }`
  - `pref -> save`: `{ displayed: false, effective: false, next: false }`
  - `external`: `{ displayed: false, effective: false, next: false }`
  - `late` (delayed `update-state` event): `before delayed event false`, `{ first: 'late', last: 'save', displayed: false, effective: false, next: false }`
- Astra `invalidate.mjs` verbatim probe against built `dist/`: **PASS**
  - `queued preferences after session change 0 saved false`

---

## Track B — Production UI State Integrity (PR #132 · `codex/neon-b03b` → `codex/r6-b03b`)

- **Parent commit**: `eb12b5b42d2f43f3520318baa4b3f42f6942d1e0`
- **UI candidate commit**: `3832f57ae3f1a7b3c16dfb164bd386b60687db62`
- **Scope**: `D-1` family & `D-53` delayed initial read invalidation, `seq` ordering, contradictory/transitional snapshot rejection, offline/unknown action gating for `lock` and `autostart-toggle`.

### Source changes
1. `crates/softlock-app/src/ipc/bridge.ts`:
   - Adopted SL-01's `seq`-ordered `TauriBridge` state projection and `KNOWN_STATES` contradiction check (`dto.locked === (dto.state !== "Unlocked")`).
   - Ordered `listen(gen)` before `refresh(gen)` in `startSession(gen)` and tracked `ownerEventGen` so a delayed initial `owner_view` read cannot overwrite a disconnect or newer `owner-view` event even without synthetic sequences.
   - Changed `getAutostart()` to return `Promise<boolean | null>` (`null` on IPC failure instead of fabricated `false`).
2. `crates/softlock-app/src/App.svelte`:
   - Disabled `data-testid="lock"` when `controlsDisabled` (`!view.editing`) and `data-testid="autostart-toggle"` when `controlsDisabled || startupPending || autostartEnabled === null` (with `indeterminate={autostartEnabled === null}`).
   - Required `view.serviceRunning && view.locked && view.state === "Locked"` for `statusConfirmedLocked`.
3. `crates/softlock-app/e2e/smoke.spec.ts`:
   - Aligned `tray lock now and the app button record tray and app sources` with SL-01's disabled `lock` button assertion while locked.
4. `crates/softlock-app/e2e/b03b.spec.ts`:
   - Converted Astra's `delayed.mjs` and `matrix.mjs` into permanent deterministic regression tests:
     - `D-1 & D-53: delayed initial owner_view cannot overwrite disconnect event or restore stale version`
     - `D-1 & D-53: out-of-order and contradictory snapshots stay unknown with lock and startup disabled`

### Verification evidence (on `3832f57ae3f1a7b3c16dfb164bd386b60687db62`)
- `npm.cmd run check` (`svelte-check`): **PASS** (0 errors)
- `npm.cmd run build`: **PASS**
- `npm.cmd run test:e2e -- --workers=1`: **PASS** (`34 passed`)
- `node review/review.test.mjs`: **PASS**
- `node review/b03a.test.mjs`: **PASS** (0 `review/` imports in `src/`, 0 sample claims in `src/ui/`, contrast/a11y/200%/forced-colors pass)
- `cargo test --locked -p softlock-core --test name_guard`: **PASS** (`4 passed`)
- Astra `delayed.mjs` verbatim probe against built `dist/`: **PASS**
  - `disconnect SoftLock status unknown Unavailable`
  - `delayed initial read SoftLock status unknown Unavailable`
- Astra `matrix.mjs` verbatim probe against built `dist/`: **PASS**
  - `10`: `SoftLock is off 1.2.3 lock enabled true startup false`
  - `11`: `SoftLock status unknown Unavailable lock enabled false startup false`
  - `9` (stale): `SoftLock status unknown Unavailable lock enabled false startup false`
  - `12`: `SoftLock is off 1.2.4 lock enabled true startup false`
  - `13`: `SoftLock is on Unavailable lock enabled false startup false`
  - `14` (contradictory `Locked` + `locked=false`): `SoftLock status unknown Unavailable lock enabled false startup false`
  - `15` (`Unknown` + `locked=false`): `SoftLock status unknown Unavailable lock enabled false startup false`
  - `16` (contradictory `Arming` + `locked=false`): `SoftLock status unknown Unavailable lock enabled false startup false`
  - `17` (offline): `SoftLock status unknown Unavailable lock enabled false startup false`

---

## Visual Development Candidate Build Manifest (Non-Release, Embedded Frontend)

- **Classification**: Visual evaluation development executable ONLY (not physically qualified protection build, not a public release).
- **Source branch / commit**: `codex/neon-b03b` @ `3832f57ae3f1a7b3c16dfb164bd386b60687db62`
- **Build commands**:
  1. `cd crates/softlock-app; npm.cmd run build`
  2. `cargo build --locked -p softlock-app --features custom-protocol`
- **Output executable**: `target/debug/softlock-app.exe`
  - **Size**: `16,403,968` bytes
  - **SHA-256**: `852879F347B5F87989CF0ED2185500C4FDD6E0673AEEC24837F428C8CFDA006D`
- **`Cargo.lock` SHA-256**: `F197B708E6AFC494321F850F5799CD806888810FDD43AB4E757221715794AE93`
- **Safe visual evaluation**: Run `target\debug\softlock-app.exe` directly without installing over `v0.1.11` or starting/modifying the installed Windows service. Close the window to exit; no persistent registry or service changes are performed.

---

## Known Limitations & Remaining Open Items

- **Unverified / separately tracked**:
  - `D-14` (configuration file durability on Windows) — separate engineering track; not claimed resolved by Track A.
  - `D-38` (full Windows runner qualification) — requires disposable Windows runner.
  - `D-47` (500 ms Windows timing qualification) — requires disposable Windows runner comparison.
  - No installed SoftLock Windows service or physical lock protection was exercised in this round.
- **Next gated milestones (awaiting Astra independent acceptance of PR #130 and PR #132)**:
  1. Ancestry-preserving combined development integration of accepted PR #130 + PR #132 (`src/App.svelte`, `src/ipc/bridge.ts`, `e2e/smoke.spec.ts`).
  2. `B-03C` page-level Apple HIG visual revamp (Home/readiness, Settings rows/groups, Lock-screen appearance, accurate previews, onboarding, authentication, recovery/diagnostics, Updates/About).
