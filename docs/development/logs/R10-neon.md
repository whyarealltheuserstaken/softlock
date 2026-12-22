# R10 Development Log — Neon (2026-12-13)

- **Authoritative intake**: `origin/codex/r4-integration` (`7dd6c8e93803d6e1d8ca3df094e4cbd1e1a20a11`), `docs/development/assignments/R9.md`, `origin/codex/b03c-pages` (`113db7295abd6844501393a2f481d5f8ab0a4792`), `docs/development/assignments/B-03C.md`, `PR130-05.md`, `PR132-03.md`.
- **Implementer**: Neon. **Independent reviewer**: Codex / Astra.
- **No self-approval, no merge to `main`, no production install over `v0.1.11`, no live lock on working desktop.**

---

## Track A — Engineering C5 (PR #130 · `codex/neon-sl01-followup` → `codex/r4-qa-sl01`)

- **Parent commit**: `4c6e8233d29ad89259b74bb18fe9e5dc2f22b877`
- **Candidate commit**: `276a7c8f637ad431f7aabaebc2381da10ba79542`
- **Scope**: Remaining `D-51` (`external9.mjs`, `check9.mjs`) and `D-54` (`writer9.py`, registrar outcomes, offer/watcher unification).

### Source changes
1. `crates/softlock-app/src-tauri/src/owner.rs`:
   - Added `HotkeyRegistrationOutcome` (`NewRegistered`, `PreviousRestored`, `NeitherRegistered`, `Unknown`) encoded across `WM_REPLACE_HOTKEY` (`to_lresult`/`from_lresult`).
   - Unified `save_settings_and_register_with`, `accept_config`, and `observe_config` around a single revision-bound helper `apply_document_and_register_with` holding `CONFIG_WRITE_LOCK` and removed the unsafe `keep_hotkey_registered`.
   - Checked rollback `PutConfig` outcome AND post-rollback `GetConfig` readback separately; only reports `"kept the previous hotkey"` when `PreviousRestored` AND rollback `Applied` AND readback matches `previous_toml`.
   - Expanded `d54_hotkey_registration_refusal_compensates_only_at_exact_applied_revision` to assert all 7 cases (`PreviousRestored`, `NeitherRegistered`, `Unknown`, rollback readback divergence, `Conflict`, transport disconnect, and offer/disk-watcher path).
2. `crates/softlock-app/src/ipc/bridge.ts`:
   - Centralized authoritative settings adoption in `adoptAuthoritativeSettings(settings, extra)` used by `loadSettings`, `acceptOnService`, `saveSettings`, and `confirmSensitiveChange` (fixes `external9.mjs`).
   - Split shared `this.updates` counter into independent `telemetryGen` (`checkUpdates`, `installUpdate`, initial `update_state`) and `prefCmdGen` (`setUpdateChannel`, `setUpdateAutoCheck`) so concurrent `check_updates` never swallows preference receipts (fixes `check9.mjs`).
3. `crates/softlock-app/e2e/outcomes.spec.ts`:
   - Converted `external9.mjs` and `check9.mjs` (both completion orders, success + rejection) into permanent deterministic Playwright tests.

### Verification evidence (on `276a7c8f637ad431f7aabaebc2381da10ba79542`)
- `cargo fmt --all -- --check`: **PASS** (exit 0)
- `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read`: **PASS** (`30 passed; 0 failed`)
- `npm.cmd run check` / `npm.cmd run build` / `npm.cmd run test:e2e -- --workers=1`: **PASS** (`38 passed`)
- Astra `external9.mjs` verbatim probe: **PASS** (`displayed false`, `next payload false`, `after reload false`)
- Astra `check9.mjs` verbatim probe: **PASS** (`false [ false, false ]`)

---

## Track B1 — Production State Integrity (PR #132 · `codex/neon-b03b` → `codex/r6-b03b`)

- **Parent commit**: `a5196b909203829bb264ed027914e0d847bbcbdd`
- **Candidate commit**: `eb9b961117fa6ab309aca5b61c34743f9e46225d`
- **Scope**: Remaining `D-1` & `D-53` (`restart9.mjs` command fencing, contradictory equal-sequence rejection, publisher epoch tracking).

### Source changes
1. `crates/softlock-app/src/ipc/bridge.ts`:
   - Added `captureFence()` / `isFenceCurrent(fence)` fencing ALL async command responses AND failures (`lock`, `hardLock`, `acceptOnService`, `declineOnService`, `refresh`).
   - Added equal-`seq` deduplication vs contradictory-duplicate fail-closed rejection (`lastSeqDtoKey`).
   - Added optional `publisher_id` epoch tracking (`publisherId`, `supersededPublishers`), never resetting `seq` on untrusted disconnect.
2. `crates/softlock-app/e2e/b03b.spec.ts`:
   - Converted `restart9.mjs` (plus stale failure and trusted publisher epoch transitions) into permanent Playwright test `D-1 & D-53 (restart9)`.

### Verification evidence (on `eb9b961117fa6ab309aca5b61c34743f9e46225d`)
- `npm.cmd run check` / `npm.cmd run build` / `npm.cmd run test:e2e -- --workers=1`: **PASS** (`35 passed`)
- Astra `restart9.mjs` verbatim probe: **PASS** (delayed unsequenced `lock_from_app` ignored after disconnect; lower `seq=1` suppressed after `seq=51`; contradictory duplicate `seq=54` fails closed to `SoftLock status unknown Unavailable false`).

---

## Track B2 — B-03C Comprehensive Apple HIG Production Page Redesign (`codex/neon-b03c` → `codex/b03c-pages`)

- **Base commit**: `113db7295abd6844501393a2f481d5f8ab0a4792` (`origin/codex/b03c-pages`)
- **UI candidate commit**: `1186398d2a60018e446a914f4ea5dac5c1236696`
- **Scope**: Production page views in `crates/softlock-app/src/ui/views/` mounted into `App.svelte` across all 8 routes (`StatusHomeView`, `LockAppearanceView`, `UnlockMethodsView`, `KeepAwakeView`, `PauseAppsView`, `HardeningView`, `UpdatesView`, and grouped `About`), retaining all existing state/draft ownership, `data-testid`s, and security boundaries in `App.svelte`.

### Highlights
- **C1/C7 Home (`StatusHomeView.svelte`)**: Authoritative status sentence, primary `Lock` action + secondary `Run setup wizard` / `Export diagnostics`, paired "At the desk" vs "Compatible software" visual cards, grouped `Readiness and service` rows, and preserved `PIN` (`Set PIN` / `View PIN`) management. `<Status live={false}>` preserves D-48 single live-region ownership.
- **C3/C4 Lock Screen (`LockAppearanceView.svelte`)**: Responsive 2-column layout (sticky preview beside controls on `>= 900px`, preview at top on compact `< 900px`), borderless mode selector, context-sensitive dimming (hidden under Opaque/See-through without clearing saved `dim_percent`) and background color (hidden under See-through), live computed WCAG contrast ratio badge under Opaque, `X / 200` message character count, and real `Intl.DateTimeFormat` clock/date preview explicitly badged `"Approximate preview · Not a live lock"`.
- **C2 Settings (`KeepAwakeView.svelte`, `PauseAppsView.svelte`, `HardeningView.svelte`)**: Borderless `Section` + `Row` groups replacing legacy nested cards, inline `<details>` disclosure for thermal sensors and hardening controls, preserved Suspend warning and unpausable app reasons.
- **C6/C8 Unlock Methods, Updates & About (`UnlockMethodsView.svelte`, `UpdatesView.svelte`, `App.svelte`)**: Priority badges + keyboard Move actions, grouped Updates metadata/channel/downgrade confirmation, and grouped About metadata + verbatim installer transparency disclosures.

### Verification evidence (on `1186398d2a60018e446a914f4ea5dac5c1236696`)
- `npm.cmd run check` (`svelte-check`): **PASS** (0 errors)
- `npm.cmd run build`: **PASS**
- `npm.cmd run test:e2e -- --workers=1`: **PASS** (`35 passed`, including WCAG 2.2 AA axe scans across all 8 screens in light/dark/locked, keyboard-only navigation, 320/719/720/899/900/1150px, 200% text, forced-colors, and B-03C disclosure/preview test)
- `node review/review.test.mjs` & `node review/b03a.test.mjs`: **PASS** (0 `review/` imports in `src/`, 0 sample claims in `src/ui/`, contrast checks pass across all 3 palette blocks)
- `cargo test --locked -p softlock-core --test name_guard`: **PASS** (`4 passed`)

---

## Owner Visual Evaluation Build Manifest (B-03C Embedded Frontend, Non-Release)

- **Classification**: Visual evaluation development executable ONLY (not physically qualified protection build, not a public release).
- **Source branch / commit**: `codex/neon-b03c` @ `1186398d2a60018e446a914f4ea5dac5c1236696`
- **Build commands**:
  1. `cd crates/softlock-app; npm.cmd run build`
  2. `cargo build --locked -p softlock-app --features custom-protocol`
- **Output executable**: `target/debug/softlock-app.exe`
  - **Size**: `16,409,088` bytes
  - **SHA-256**: `48F261C59D1F262292B40544738ED7FF1EB664855A55A6FEEAC70D1D810689A6`
- **`Cargo.lock` SHA-256**: `F197B708E6AFC494321F850F5799CD806888810FDD43AB4E757221715794AE93`
- **Safe visual evaluation**: Launch `target\debug\softlock-app.exe` directly without installing over `v0.1.11` or altering the installed Windows service. Close the window to exit.

---

## Known Limitations & Next Gate
- `D-14`, `D-38`, `D-47`, and the cancelled Windows 2025 MSI runner job remain separately tracked on the qualification track; no installed service or physical lock protection was exercised.
- Combined ancestry-preserving development integration (`codex/r9-combined`) of accepted PR #130 + PR #132 + `codex/neon-b03c` proceeds immediately upon Astra's independent acceptance.
