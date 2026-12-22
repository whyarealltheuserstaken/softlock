# R7 Implementation Log · Track A (SL-02 C2 / D-13) & Track B (B-03B Production UI Mount)

- **Timestamp:** 2026-12-13T11:34:00-08:00 (America/Los_Angeles)
- **Actor / Role:** Neon (primary implementation owner)
- **Status:** `IMPLEMENTED` / `UNDER REVIEW` (visual development candidate only — NOT installed, NOT physically qualified, NOT released, NOT self-approved)

---

## 1. Track A — Engineering (`SL-02 C2` / D-13 at Configuration Write Boundary)

- **Branch / Base:** `codex/neon-sl01-followup` → `codex/r4-qa-sl01` (`3d8d3cb6cb8040fd54e2d900c0d3c4c53c2b3d90`)
- **PR:** [#130](https://github.com/whyarealltheuserstaken/softlock/pull/130)
- **Previous reviewed head → New immutable head:** `6514c31db48099a7f0a214b520b665de82336566` → **`60aed8ce2aea01d762b4fe38f4d4e4a2c86a6eb3`**
- **Preserved:** Verified `D-8`, `D-39`, `D-40`, `D-41`, and `D-42` corrections intact.

### Source Changes (`60aed8c`)
- `crates/softlock-app/src-tauri/src/owner.rs`:
  - Added shared `CONFIG_WRITE_LOCK: Mutex<()>` serializing `save_settings` and `set_update_settings` at the Rust write boundary.
  - Extracted testable `save_settings_with` and `set_update_settings_with` functions:
    - `save_settings_with` reads the fresh `GetConfig` document + `revision`, refuses to write defaults on read/parse failure, copies authoritative `updates` (`channel`, `auto_check`) from that same fresh document before serializing TOML, preserves `Conflict` without silent retry, and verifies effective state via a fresh post-write `GetConfig` readback before reporting synchronized success (returning an explicit uncertainty error if readback fails).
  - Added 3 authority-level Rust unit tests: `d13_raw_stale_client_control_demonstrates_unsafe_overwrite`, `d13_save_settings_preserves_authoritative_update_prefs_and_verifies_readback`, and `d13_conflict_read_failure_and_readback_failure_never_silently_overwrite_or_succeed`.
- `crates/softlock-app/src/ipc/bridge.ts`:
  - Added FIFO `writeQueue` (`enqueueWrite`) in `TauriBridge` serializing `saveSettings`, `confirmSensitiveChange`, `setUpdateChannel`, and `setUpdateAutoCheck` cleanly without deadlock and merging the latest confirmed `updates` right before sending on the serialized boundary.
- `crates/softlock-app/e2e/outcomes.spec.ts`:
  - Updated overlapping-operation E2E tests for queued serialization, proving the second operation waits without deadlock and preserves both preference and unrelated edits.

### Verification (Track A @ `60aed8c`)
- `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read`: **28/28 PASS** (0.04s).
- `npm.cmd run check`: 0 errors; `npm.cmd run build`: PASS; `npm.cmd run test:e2e`: **33/33 PASS** (15.2s).
- GitHub CI runs for `60aed8c`: [Windows hardware suite](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49153244978) (PASS), [CI](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49153245055) (in progress), [Universal](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49153245005) (in progress), [OS lock fail-closed](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49153245238) (in progress).
- **Still open / not claimed resolved:** `D-14` (durable service revision), `D-38` (disposable symlink-capable runner), `D-47` (matched-runner CI timing qualification).

---

## 2. Track B — Apple HIG Production UI/UX Mount (`B-03B`)

- **Branch / Base:** `codex/neon-b03b` from `origin/codex/r6-b03b` (`e6116e07f55c058f2dcd6ffcc41b0b86aa2959db`)
- **Verified ancestry:** Descendant of both `#131` (`91663cdeab9a27c2793e175c6e1764c0ebc73546`) and `v0.1.11` (`05dfb699e53a58efcfe9742944f1c212a36babc6`).
- **Code candidate commit:** **`02b398a8630d81fbce61f689276d0d1831854f49`**

### Source Changes (`02b398a`)
- **D-48 (`AppShell.svelte`, `ProductionPreview.svelte`, `App.svelte`):** Added `statusLive` prop on `AppShell` so only ONE live region owns announcements at any time (polite `role="status"` in normal/unknown states; assertive `role="alert"` on blocking errors/locked banner while `statusLive={false}`).
- **D-49 (`AppShell.svelte`):** Added `focusin` zone tracking + `ResizeObserver` on `.sl-shell-root` that transfers focus to the visible `Menu` button when shrinking hides a focused rail item, and restores focus to the visible active rail route when expanding from `Menu` — without ever stealing focus from content, open dialogs, or form inputs.
- **Production Mount (`main.ts`, `App.svelte`, `AppShell.svelte`):**
  - Imported `src/ui/tokens.css` at the real Svelte entry point (`main.ts`).
  - Mounted `AppShell` as the single keyboard-accessible route owner in `App.svelte` across all 8 routes (`Status`, `Lock screen`, `Unlock methods`, `Keep awake & online`, `Pause apps`, `Hardening`, `Updates`, `About service`), with URL hash synchronization and `hidden` route panes so state owners (`draft`, `draftDirty`, `view`, `pin`, `wizardOpen`) remain mounted across route switches, resize, and theme changes.
  - Added unified `DraftBar` in `AppShell`'s `footer` snippet when `draftDirty` is true (`Discard` / `Apply changes`), and moved `settings-saved` feedback so it displays on any settings route.
  - Migrated About to display real application version, background service version (or `Not yet checked` / unavailable), and Apache 2.0 license above the exact byte-for-byte `serviceTransparency` disclosure (`data-testid="about-service"`).
  - Replaced legacy Mica/dark CSS tokens in `App.svelte` with unified contrast-verified `tokens.css` variables for light, dark, and Windows forced-colors modes.
- **Regression tests (`e2e/b03b.spec.ts`, `e2e/smoke.spec.ts`, `review/b03a.test.mjs`):**
  - Added `e2e/b03b.spec.ts` verifying dirty route round-trips, `DraftBar` Discard/Apply, D-43 compact focus & Escape invoker restore, D-48 single live region, D-49 bidirectional resize focus preservation, `320/719/720/899/900/1150` px widths, `100%/200%` text scaling, light/dark/forced-colors, axe WCAG 2.2 AA, and real production captures.

### Verification (Track B @ `02b398a`)
- `npm.cmd run check`: 0 errors; `npm.cmd run build`: PASS (0 review/simulation strings in `dist/`).
- `npm.cmd run test:e2e`: **31/31 PASS** (16.3s) — `b03b.spec.ts` (4/4) + `smoke.spec.ts` (27/27).
- `node review/review.test.mjs`: PASS (`Component checks passed`).
- `node review/b03a.test.mjs`: PASS (including D-48 & D-49 + Astra `c1announce.mjs` verified).
- `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**.

---

## 3. DEVELOPMENT ONLY Build Manifest (Visual Evaluation — Track B `02b398a`)

- **Classification:** **DEVELOPMENT ONLY** (uninstalled, unsigned dev executable for visual inspection; NOT a physically qualified protection build or release).
- **Source SHA:** `02b398a8630d81fbce61f689276d0d1831854f49` (parent `e6116e07f55c058f2dcd6ffcc41b0b86aa2959db`, `v0.1.11` ancestor `05dfb699e53a58efcfe9742944f1c212a36babc6`).
- **Command:** `cargo build --locked -p softlock-app` (Windows x64, `dev` profile, locked `Cargo.lock`).
- **`Cargo.lock` SHA-256:** `F197B708E6AFC494321F850F5799CD806888810FDD43AB4E757221715794AE93`

| Artifact | Size (bytes) | SHA-256 | Signature | Notes |
|---|---:|---|---|---|
| `target\debug\softlock-app.exe` | 16,348,672 | `290BAF3037E749A5AC71B16921CCBCB194C4FED5056E1020A8B6832899F1E07D` | Unsigned (dev) | Real production Svelte/Tauri UI (`B-03B`) |

### Installation, Evaluation & Recovery Notes
- **Do not install** onto a working desktop or replace an installed `v0.1.11` MSI.
- For visual evaluation only, launch the dev binary without triggering a live lock; if evaluating on an isolated Windows lab VM, follow `docs/RECOVERY.md` and `docs/testing/R6/BUILD.md` after Astra accepts the combined candidate.
- **Rollback:** Revert `02b398a` on `codex/neon-b03b` or close the B-03B draft PR; `codex/r6-b03b` and `main` remain untouched.
