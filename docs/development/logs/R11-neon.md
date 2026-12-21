# R11 Release Finalization Log & Defect Audit — Neon (2026-12-14)

- **Authoritative intake**: `origin/codex/r4-integration` (`1ad5965542bcd0971efb436e0a479a5985ac38cf`), `docs/development/assignments/R10.md`, `docs/testing/R10/ALPHA.md`, `PR130-06.md`, `PR132-04.md`, `PR133-01.md`.
- **Feature freeze**: Active. Zero discretionary features added; only release-blocking defect corrections implemented.
- **No self-approval, no merge to `main`, no unapproved combined MSI or production install.**

---

## 1. Expedited Independent Acceptance Candidates

### PR #130 — Engineering (`codex/neon-sl01-followup` → `codex/r4-qa-sl01`)
- **Parent**: `276a7c8f637ad431f7aabaebc2381da10ba79542`
- **Candidate**: `91f325160fcd639bcdd80e9309abb3d692f3f238`
- **Fixes**:
  - **D-55 (CI Clippy blocker)**: Removed unused private `config_revision()` helper in `crates/softlock-app/src-tauri/src/owner.rs` (zero callers; zero lint suppressions).
  - **D-59 (P0)**: Removed `WTSUnRegisterSessionNotification(hwnd)` from `replace_registered_hotkey_on_window_thread` so `WM_WTSSESSION_CHANGE` stays registered for the full owner window lifetime; stopped `replace_registered_hotkey` from claiming `NewRegistered` on missing HWND (`WINDOW == 0` → `Unknown`) or unverified unchanged chord (`HOTKEY_STATE != HOTKEY_REGISTERED`).
  - **Permanent test**: Added `d59_hotkey_swap_preserves_session_notification_and_missing_hwnd_returns_unknown` in `owner.rs`.
- **Verification**:
  - `cargo fmt --all -- --check`: **PASS** (exit 0)
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (exit 0, zero suppressions)
  - `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read --test-threads=1`: **PASS** (`31 passed; 0 failed`)

### PR #132 — State Integrity (`codex/neon-b03b` → `codex/r6-b03b`)
- **Parent**: `eb9b961117fa6ab309aca5b61c34743f9e46225d`
- **Candidate**: `7031066d76e62dd652f65b590dcdebf1ec9147bc`
- **Fixes**:
  - **D-56 (P0)**: Validated `seq`, `transport`, and payload consistency in `TauriBridge.apply` BEFORE retiring an active `publisherId`, and rejected untagged downgrades (`!hasPublisher`) once an ordered publisher is established.
  - **Permanent test**: Converted `epoch10.mjs` into permanent assertions inside `e2e/b03b.spec.ts`.
- **Verification**:
  - `npm.cmd run check` / `npm.cmd run build` / `npm.cmd run test:e2e -- --workers=1`: **PASS** (`35 passed`)
  - Astra `epoch10.mjs` verbatim probe: **PASS** (`malformed` fails closed without retiring `B`, `valid-B2` recovers, `untagged` ignored)
  - Astra `restart9.mjs` verbatim probe: **PASS** (all prior delayed/monotonic/contradictory-duplicate assertions retained)

### PR #133 — Production Apple HIG UI (`codex/neon-b03c` → `codex/b03c-pages`)
- **Parent**: `053cdbada29b2c5a1f29b994f71686b3e6900d09`
- **UI candidate**: `813e3ed00c761818b6f1e30124271357106c2ba9`
- **Fixes**:
  - **D-57 (P0)**: Replaced Home status badge/sentence in `StatusHomeView.svelte` and `App.svelte` with an exhaustive authoritative phase mapping (`Unlocked`/`Ready`, `Locked`/`Lock reported`, `Arming`, `Unlocking`, `FailingClosed`/`Switching to Windows lock`, `OsLocked`/`Windows lock active`, `Recovering`, `Unknown`/`Status unknown`). Never labels transitional or unknown states as `Ready`; never claims physical coverage from service state alone.
  - **D-58 (P0)**: Projected `view.settings.lock` (authoritative effective settings) instead of `draft.lock` onto `StatusHomeView`, displayed explicit `Unavailable` when disconnected, surfaced explicit `Unsaved changes` status while `draftDirty` is true, and disabled `data-testid="lock"` until unsaved drafts are applied or discarded.
  - **Permanent tests**: Converted `states10.mjs` and `dirty10.mjs` into permanent Playwright assertions in `e2e/b03b.spec.ts`.
- **Verification**:
  - `npm.cmd run check` / `npm.cmd run build` / `npm.cmd run test:e2e -- --workers=1`: **PASS** (`37 passed`, including full 8-route WCAG 2.2 AA axe sweep)
  - Astra `states10.mjs` verbatim probe: **PASS** (all 8 phases labeled accurately; `lock` enabled ONLY in `Unlocked`)
  - Astra `dirty10.mjs` verbatim probe: **PASS** (`Opaque` + `Ctrl+Alt+Shift+L` effective preserved, explicit unsaved notice, `lock` disabled, `0` saves)
  - `node review/review.test.mjs`, `node review/b03a.test.mjs`, `cargo test --locked -p softlock-core --test name_guard`: **PASS**

---

## 2. Complete Release-Blocking Defect Audit (`R6-MATRIX.md`)

| Defect IDs | Classification | Status / Evidence |
|---|---|---|
| **D-55, D-56, D-57, D-58, D-59** | **Combined-integration & Private-alpha blockers** | Fixed & verified locally in PRs `#130` (`91f3251`), `#132` (`7031066`), `#133` (`813e3ed`). Awaiting Astra expedited targeted review. |
| **D-14** | **Private-alpha blocker** | Durable service configuration persistence & atomic revision ownership across service restart/reboot. Remains an independent service track subject to storage decision approval before private alpha. |
| **D-9, D-15, D-26, D-29** (SL-03/04/05) | **Private-alpha blocker** | Viable authentication, credential consistency, teardown, and authorized recovery require combined build + disposable Windows / physical qualification per `ALPHA.md`. |
| **D-5, D-6, D-18, D-19, D-22** (SL-07) | **Private-alpha blocker** | MSI clean install, upgrade from `v0.1.11`, interrupted upgrade, clean removal, and rollback must be qualified on disposable Windows after `codex/r10-combined`. |
| **D-16, D-17, D-27** (SL-05/08) | **Private-alpha blocker** | Physical walk-up input restriction, multi-monitor coverage, approved agent continuity, and 10 consecutive lock/return cycles on disposable hardware per `ALPHA.md`. |
| **D-38, D-47** | **Qualification requirement** | D-38 requires symlink-capable disposable Windows runner; D-47 requires matched Windows runner timing comparison under unchanged 500 ms threshold. |
| **D-11, D-21, D-30** (SL-06/SL-12) | **Public-beta / Release blocker** | Native lock-host readability parity, multi-DPI/Narrator accessibility, and privacy-reviewed diagnostics export. |
| **D-8, D-13, D-39–D-54** | **Verified at tested scope** | Retained across PR #130 / #132 / #133; must be re-verified on `codex/r10-combined`. |
| Duplicate section headings / unused CSS in `App.svelte` | **Nonblocking / Deferred** | Explicitly deferrable per `ALPHA.md` ("may wait if no usability or accessibility failure results"). |

---

## 3. Next Gate — `codex/r10-combined` & `ALPHA.md` Qualification
Immediately upon Astra's independent acceptance of PR `#130` (`91f3251`), PR `#132` (`7031066`), and PR `#133` (`813e3ed`):
1. Create `codex/r10-combined` from `origin/codex/r4-integration` preserving full release + PR `#130` + PR `#132` + PR `#133` ancestry (no squash).
2. Resolve `src/ipc/bridge.ts`, `src/App.svelte`, `e2e/b03b.spec.ts`, and `e2e/smoke.spec.ts` preserving all verified guarantees from all three candidates.
3. Run full workspace Rust tests, `fmt`, `clippy -- -D warnings`, all Playwright E2E + R7–R10 probes, and build the immutable Windows x64 qualification package (app, service, broker, lock host, MSI, SHA-256 manifest) for disposable Windows and physical `ALPHA.md` qualification.
