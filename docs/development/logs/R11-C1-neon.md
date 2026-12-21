# R11-C1 Release Blocker Closure Log — Neon (2026-12-16)

- **Authoritative intake**: `origin/codex/r4-integration` (`d9a9ef2dd3f5d80a92b011d05ff13c1eda5f92ef`), `docs/development/assignments/R11.md`, `PR130-07.md`, `PR132-05.md`, `PR133-02.md`.
- **Feature freeze**: Active. Zero discretionary features; only release-blocking defect fixes and the owner-approved bounded D-14 storage correction.
- **No self-approval, no merge to `main`, no production install, no credential/policy migration.**

---

## 1. PR #130 — Engineering (`codex/neon-sl01-followup` → `codex/r4-qa-sl01`)
- **Parent**: `d30303cc6c2e13f06599e2bdb8561bc962a69bf7`
- **Candidate**: `201f8cac893234f19580f67c9b19a981ada81665`
- **D-59 fixes** (`crates/softlock-app/src-tauri/src/owner.rs`):
  - Added `IsWindow(Some(hwnd))` + `owner_tid == 0` validation BEFORE the `same_hotkey` shortcut in `replace_registered_hotkey` so unexpected live owner-window loss returns `HotkeyRegistrationOutcome::Unknown` (never `NewRegistered`) and resets `WINDOW = 0` and `HOTKEY_STATE = HOTKEY_UNKNOWN`.
  - Cleared `HOTKEY_STATE = HOTKEY_UNKNOWN` on owner-window teardown and `WM_DESTROY`.
  - Moved `OWNER_WINDOW_TEST_LOCK` to module scope with a panic-safe RAII `GlobalWindowResetGuard` acquired by all 4 tests that mutate `WINDOW`/`HOTKEY_STATE`/`CONFIG_ERRORS`.
  - Strengthened `d59_hotkey_swap_preserves_session_notification_and_missing_hwnd_returns_unknown` to require `WTSRegisterSessionNotification` success, test BOTH successful swap and blocker-refused swap (`PreviousRestored`), verify `WTSUnRegisterSessionNotification` stays registered across both, and assert destroyed-HWND live loss returns `Unknown`.
- **Verification**:
  - `cargo fmt --all -- --check`: **PASS** (exit 0)
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (exit 0)
  - `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**
  - `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read`: **31/31 PASS across 3× parallel runs + 1× serial (`--test-threads=1`) run**.

---

## 2. PR #134 — Owner-Approved Bounded D-14 Durable Storage (`codex/neon-d14-storage` → `codex/r4-qa-sl01`)
- **Base**: `201f8cac893234f19580f67c9b19a981ada81665` (PR #130)
- **Candidate**: `06aca171a183304e66016346b80aea8e0f242dd9`
- **Red-to-Green Reproduction (`restart11.rs`)**:
  - **Before**: `before=2 after=1 equal_document=false` (`FAILED`).
  - **After**: `before == after` (`PASSED`).
- **Changes**:
  - `crates/softlock-core/src/config.rs` & `controller.rs`: Added `install_startup_with_revision` and `restore_state` (for atomic rollback on persistence failure).
  - `crates/softlock-service/src/authority.rs`: Unified ordinary and confirmed `PutConfig` through atomic persistence (`config.state.json` + `config.toml` via temp file + `sync_all()` + atomic replace, rejecting symlinks/reparse points) BEFORE reporting `ResponseKind::Applied`; rolls back in-memory config & revision if persistence fails; restores `(toml, revision)` on `load_existing_config` when `config.state.json` matches and falls back cleanly to `config.toml` if missing or truncated/corrupt. Credentials and credential storage are untouched.
  - `crates/softlock-service/tests/d14_durable_config.rs`: Permanent regression suite covering `restart11.rs` recreation, stale-writer conflict, failed commit rollback, and corrupt state-record fallback.
- **Verification**:
  - `cargo fmt --all -- --check`: **PASS**
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS**
  - `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**
  - `cargo test --locked -p softlock-service --test d14_durable_config`: **4/4 PASS**

---

## 3. PR #132 — State Integrity (`codex/neon-b03b` → `codex/r6-b03b`)
- **Parent**: `7031066d76e62dd652f65b590dcdebf1ec9147bc`
- **Candidate**: `4207dbe974f0db39eb6abe79ac41049425e19019`
- **D-56 fixes** (`crates/softlock-app/src/ipc/bridge.ts`, `e2e/b03b.spec.ts`):
  - Added `canonicalPublisherId()` rejecting empty, whitespace-only (`" "`), leading/trailing whitespace, control characters, and non-string values BEFORE mutating `publisherId`, `supersededPublishers`, `seq`, or `view`.
  - Converted `epoch11.mjs` into permanent Playwright assertions in `e2e/b03b.spec.ts`.
- **Verification**:
  - `npm.cmd run check` / `build` / `test:e2e -- --workers=1`: **35/35 PASS**
  - Astra `epoch11.mjs` verbatim probe: **PASS** (`current SoftLock is on current false` → `blank SoftLock is on current false` → `real SoftLock is on real false`).

---

## 4. PR #133 — Production Apple HIG UI (`codex/neon-b03c` → `codex/b03c-pages`)
- **Parent**: `886c31fb0ef63b4716c8d60b1a4c4c725a98bea0`
- **UI candidate**: `c1e306ff4cf5ee9494a1c37fdb2f419e7bfe2c7e`
- **D-57 fixes** (`crates/softlock-app/src/ipc/bridge.ts`, `StatusHomeView.svelte`, `e2e/b03b.spec.ts`):
  - Added `settingsLoaded` contract to `OwnerView` (`false` until `get_settings` resolves, reset to `false` on disconnect/fail-closed, re-fetched on reconnect/unlock).
  - Blocked `Ready`, default cover/shortcut claims, and `Lock` activation while `!view.settingsLoaded` (`Loading settings` / `Loading` plate) or while `view.configOffer` is pending.
  - Converted `pending11.mjs` into permanent Playwright assertions in `e2e/b03b.spec.ts`.
- **Verification**:
  - `npm.cmd run check` / `build` / `test:e2e -- --workers=1`: **38/38 PASS**
  - Astra `pending11.mjs` verbatim probe: **PASS** (`Loading settings`, `lock` enabled: `false`)
  - Astra `states10.mjs` & `dirty10.mjs` verbatim probes: **PASS**
  - `review/review.test.mjs`, `review/b03a.test.mjs`, `name_guard` (4/4): **PASS**

---

## 5. Qualification Infrastructure Readiness Note
- Automated Windows MSI (`windows-2022` & `windows-2025`), `seam 3` service authority, and hardware-suite workflows are active on GitHub Actions.
- Local Hyper-V access requires elevated host virtualization permissions; full interactive `ALPHA.md` hardware qualification (Hello hardware, physical keyboard/mouse, multi-monitor hotplug/scaling, 10 consecutive clean return cycles) remains gated on Astra's independent acceptance of PRs `#130`, `#132`, `#133`, and `#134`, followed by `codex/r10-combined` build + MSI hash verification and lab-operator execution on a disposable Windows machine.
