# R11-C3 Implementation Log — Neon

- **Date**: 2026-12-21
- **Authoritative baseline**: `origin/codex/r4-integration` @ `b7f3d4e7beb0277e7cfc21162b497258c4acc3eb` (`docs/development/assignments/R11-C3.md`, `docs/testing/R11-C2/README.md`)
- **Mode**: Release finalization (feature freeze active; PR #130 preserved unchanged at `201f8cac893234f19580f67c9b19a981ada81665`)

## Candidate Heads Submitted for Independent Review

| Track | PR | Branch | Parent | Submitted Head |
|---|---|---|---|---|
| Engineering (SL-01 / D-59) | #130 | `codex/neon-sl01-followup` | — | `201f8cac893234f19580f67c9b19a981ada81665` *(accepted, unchanged)* |
| Configuration Authority (D-14) | #134 | `codex/neon-d14-storage` | `80e2e514` | `a05cbcd5c2d6d18f1070d6e51e590f54d70c1ecc` |
| Session Lifecycle (D-56) | #132 | `codex/neon-b03b` | `cd550978` | `1fa4b4abb7f2b3ade3e9b5e59827013dca2831b6` |
| Settings Lifecycle & D-39 (D-57) | #133 | `codex/neon-b03c` | `2eaa212b` | *(this commit)* |

---

## 1. PR #134 (`codex/neon-d14-storage`) — D-14 Cross-Process Authority & Mirror Integrity

- **Commit**: `a05cbcd5c2d6d18f1070d6e51e590f54d70c1ecc`
- **Files**: `crates/softlock-service/src/authority.rs`, `crates/softlock-service/tests/d14_durable_config.rs`
- **Contract implemented**:
  - **Cross-process writer & startup serialization (`acquire_config_dir_lock`)**: Acquires both the in-process mutex and an OS-level exclusive `File::lock()` (`LockFileEx` on Windows, `flock` on Unix) on `.config.lock` (refusing symlinks/reparse points) across `load_existing_config` and `handle_public(PutConfig)`.
  - **Explicit authority classification (`DurableConfigStatus`)**: Distinguishes `Authoritative(record)` (valid `config.state.json`, or self-repaired from `config.state.bak.json`, with deterministic startup reconciliation of stale `config.toml` and stale mirror), `Virgin` (no state/mirror/orig artifacts), and `AuthorityLost` (state/mirror/orig artifacts exist but neither primary nor mirror is valid -> refuses `PutConfig` writes instead of silently resetting revision ownership to `1`).
  - **Mandatory backup/mirror error handling & rollback**: `config.toml.orig` preservation failure aborts first migration; denied/locked `config.state.bak.json` rolls back `config.state.json` (restoring prior bytes or removing on first commit) and `config.toml` and returns an error (`Invalid`), never acknowledging an unmirrored commit.
- **Red-to-green verification**:
  - Before (`80e2e514`): `process_c2.rs` FAIL (`double_accept=12/12`); `mirror_c2.rs` FAIL (`applied=true ack=3 restored=2 both_invalid=1 same=false`).
  - After (`a05cbcd5`):
    - `process_c2.rs` (verbatim): **PASS** (`double_accept=0/12`).
    - `mirror_c2.rs` (verbatim): **PASS** (`applied=false ack=2 restored=2 both_invalid=1 same=true`).
    - `boundary11.rs` (verbatim): **PASS** (`ack=2 state=2 restart=2 same_doc=true`, `stale_accepted=false`).
    - `lossC1.rs` (verbatim): **PASS** (`ack=2 missing=2 corrupt=2 second_authority_applied=false`).
    - `cargo fmt --all -- --check`: **PASS**; `cargo clippy --workspace --all-targets -- -D warnings`: **PASS**; `name_guard`: **4/4 PASS**; `d14_durable_config`: **10/10 PASS**; `seam2`: **39/39 PASS**.

---

## 2. D-61 Windows 2025 `journal_live` Investigation

- Downloaded and inspected GitHub Actions artifact `settings-journal-sign-in-windows-2025` (ID `17194665079`, run `50221922370`, job `154891264586`).
- **Observed chronology from `service.log` + `result.json`**:
  1. `pin result=verified` -> `lock source=app` -> `settings result=applied rows=lockdown`.
  2. `host-lost kind=exited` (after `taskkill /F /IM softlock-lockhost.exe`).
  3. `os-lock result=confirmed method=WTSDisconnectSession-console caller=service elapsed_us=115552 policy=leave-disable-lock-workstation`.
  4. `settings result=restored rows=lockdown`.
  5. Service entered `state: "OsLocked"` and rejected 5 non-console client requests (`rejected reason=session` x5).
  6. `journal_live.rs:894-908` failed with `"the host death did not disconnect the console"` while `GetStatus` returned `state: "OsLocked"`: `session_os_held()` became `false` on the hosted Windows 2025 runner while the service remained conservatively in `OsLocked` rather than clearing to `Unlocked`.
- **Conclusion**: Fail-closed protection, `WTSDisconnectSession-console` (115.5 ms), and lockdown registry restoration all succeeded; the failure was that the hosted Windows 2025 console session re-attached without clearing `OsLocked` within the `wait_until` window. No assertions or deadlines were weakened; PR #134's fresh Windows 2025 CI run on `a05cbcd5` will provide the matched comparison run.

---

## 3. PR #132 (`codex/neon-b03b`) — D-56 Session & Publisher Lifecycle

- **Commit**: `1fa4b4abb7f2b3ade3e9b5e59827013dca2831b6`
- **Files**: `crates/softlock-app/src/ipc/bridge.ts`, `crates/softlock-app/e2e/b03b.spec.ts`
- **Root cause fixed**: `listen("owner-view")` previously incremented `ownerEventGen` before `apply()` validated whether the event belonged to the active publisher, allowing an unsolicited rejected event (`{ publisher_id: "other", seq: 4 }`) to invalidate an in-flight trusted `owner_view` establishment (`C`). Moved `ownerEventGen` advancement inside `apply(..., { fromEvent: true })` so only accepted events (or active-session malformed/contradictory fail-closed events) advance `ownerEventGen`.
- **Red-to-green verification**:
  - Before (`cd550978`): `session.mjs` FAIL (`after rejected event SoftLock is off B true`, `Error: C2 ordering regression`).
  - After (`1fa4b4ab`):
    - `session.mjs` (verbatim): **PASS** (`B` -> `obsolete` ignored -> `after rejected event` establishes `C` -> `retry` stays `C` -> `invalidated` stays `Unavailable` / `lock` disabled).
    - `svelte-check`: **0 errors**; `vite build`: **PASS**; Playwright E2E: **37/37 PASS** (including permanent `D-56 (session)` and `D-56 (epochC1)`).

---

## 4. PR #133 (`codex/neon-b03c`) — D-57 Settings Operation Lifecycle & D-39 Isolation

- **Files**: `crates/softlock-app/src/ipc/bridge.ts`, `crates/softlock-app/src/App.svelte`, `crates/softlock-app/e2e/b03b.spec.ts`, `crates/softlock-app/src-tauri/src/owner.rs`
- **Root causes fixed**:
  - **D-57**: Added `captureSessionFence()` and `captureSettingsOpFence()` (`generation`, `ownerEventGen`, `settingsReadId`, `settingsOpId`) across `saveSettings`, `confirmSensitiveChange`, `declineOnService`, `lock`, `hardLock`, and `setPin`, invalidating `settingsOpId` on disconnect (`state !== "Unlocked"`) and `subscribe()`, and resetting `settingsSaved: false` on fresh `loadSettings`. Updated `App.svelte` `saveSettingsForm()` to preserve newer draft edits if the draft changed while saving.
  - **D-39**: Applied the accepted per-test-thread RAII isolation fix (`0e2d1de`) to `crates/softlock-app/src-tauri/src/owner.rs` eliminating shared `WALK_PAUSE` / `OPEN_LIMIT_MS` interference in parallel Windows tests.
- **Red-to-green verification**:
  - Before (`2eaa212b`): `save.mjs` FAIL (`old save Ready ... See-through cover ... true`, `Error: C2 ordering regression`).
  - After:
    - `save.mjs` (verbatim): **PASS** (old save discarded, Home retains `Opaque` and `lock` disabled for unsaved draft).
    - `orderC1.mjs` (verbatim): **PASS**.
    - `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read`: **22/22 PASS** in parallel (including `a_plain_config_file_is_read` and `a_walk_that_does_not_return_does_not_open_the_full_path`; non-admin `mklink` symlink test skipped locally).
    - `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**.
    - `svelte-check`: **0 errors**; `vite build`: **PASS**; Playwright E2E: **40/40 PASS** (including permanent `D-57 (save)`, `orderC1`, `pending11`, `states10`, `dirty10`).
