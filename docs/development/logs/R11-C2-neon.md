# R11-C2 Implementation Log — Neon

- **Date**: 2026-12-17 / 2026-12-18
- **Authoritative baseline**: `origin/codex/r4-integration` @ `ba7432bb8f4592263bb40d2c849e8ba4dc6f9146` (`docs/development/assignments/R11-C2.md`, `docs/testing/R11-C1/README.md`)
- **Mode**: Release finalization (feature freeze active; zero discretionary features, zero credential migrations, no `main` merge, no production installation)

## Candidate Heads Submitted for Independent Review

| Track | PR | Branch | Base | Submitted Head | Status |
|---|---|---|---|---|---|
| Engineering (SL-01 / D-59) | #130 | `codex/neon-sl01-followup` | `codex/r4-qa-sl01` | `201f8cac893234f19580f67c9b19a981ada81665` | **Accepted (unchanged)** |
| Durable Config (D-14 & D-60) | #134 | `codex/neon-d14-storage` | `codex/r4-qa-sl01` | `80e2e514fde08d51650ca69cab79d665fdece1aa` | Submitted for review |
| State Integrity (D-56) | #132 | `codex/neon-b03b` | `codex/r6-b03b` | `cd5509782ab352d12a686aa795c3c06ab378714c` | Submitted for review |
| Production UI (D-57) | #133 | `codex/neon-b03c` | `codex/b03c-pages` | *(current branch HEAD)* | Submitted for review |

---

## 1. PR #134 (`codex/neon-d14-storage`) — D-14 Durable Config & D-60 Clippy

- **Commit**: `80e2e514fde08d51650ca69cab79d665fdece1aa` (parent `06aca171a183304e66016346b80aea8e0f242dd9`)
- **Files**: `crates/softlock-service/src/authority.rs`, `crates/softlock-service/tests/d14_durable_config.rs`
- **Root causes fixed**:
  - **D-60**: Rewrote `is_reparse_or_symlink` with explicit `#[cfg(windows)]` / `#[cfg(not(windows))]` boolean expressions (eliminates `clippy::needless_bool` on Linux/macOS with zero lint suppression).
  - **D-14 (`boundary11.rs`)**: Reordered `persist_config_record` so pre-migration `config.toml.orig` is preserved once, `config.toml` is written first (failing cleanly before `config.state.json` is touched if `config.toml` is locked or unwritable), then `config.state.json` is atomically committed (rolling back `config.toml` if state commit fails), and a recoverable mirror `config.state.bak.json` is maintained.
  - **D-14 (`lossC1.rs`)**: Added process-wide `DURABLE_CONFIG_LOCK` serialization and pre-commit durable revision recheck against on-disk state (`read_persisted_config_record`) in `handle_public(PutConfig)` so an independent `ServiceAuthority` instance with an obsolete `base_revision` returns `Conflict` instead of overwriting newer committed settings. Updated `read_persisted_config_record` to recover missing or corrupt `config.state.json` from `config.state.bak.json` and self-repair `config.state.json` on startup.
- **Red-to-green evidence**:
  - `boundary11.rs` (verbatim): **PASS** (`ack=2 state=2 restart=2 same_doc=true`, `stale_accepted=false`).
  - `lossC1.rs` (verbatim): **PASS** (`ack=2 missing=2 corrupt=2 second_authority_applied=false`).
  - `cargo fmt --all -- --check`: **PASS**.
  - `cargo clippy --workspace --all-targets -- -D warnings`: **PASS** (0 warnings in `softlock-service`).
  - `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**.
  - `cargo test --locked -p softlock-service --test d14_durable_config`: **6/6 PASS** (including permanent regressions for `boundary11` and `lossC1`).
  - `cargo test --locked -p softlock-service --test seam2`: **39/39 PASS**.

---

## 2. PR #132 (`codex/neon-b03b`) — D-56 Trusted Publisher Establishment

- **Commit**: `cd5509782ab352d12a686aa795c3c06ab378714c` (parent `4207dbe974f0db39eb6abe79ac41049425e19019`)
- **Files**: `crates/softlock-app/src/ipc/bridge.ts`, `crates/softlock-app/e2e/b03b.spec.ts`
- **Root cause fixed**:
  - Previously `TauriBridge.apply()` retired an active publisher on any ordinary `owner-view` event carrying a syntactically valid unseen `publisher_id` (allowing `{ publisher_id: "unannounced", seq: 1 }` to displace an active `Locked` publisher).
  - Bound publisher establishment and replacement exclusively to trusted session initialization (`refresh()` / `owner_view`, with `{ trustedEstablish: true }`), triggered on `subscribe()` and explicit `"owner-session"` re-initialization. Ordinary `owner-view` events from previously unseen, retired, empty, whitespace, space-prefixed, or untagged publishers are rejected without mutating active publisher state. Preserved the distinct untagged native monotonic sequence contract.
- **Red-to-green evidence**:
  - Before (`4207dbe`): `epochC1.mjs` failed with `Error: D-56 current publisher lost` (`unannounced` displaced `B` and enabled `Lock`).
  - After (`cd55097`):
    - `npm.cmd run check`: **0 errors**.
    - `npm.cmd run build`: **PASS**.
    - `npm.cmd run test:e2e -- --workers=1`: **36/36 PASS**, including permanent `D-56 (epochC1)` assertions modeling trusted establishment (`pub-A` -> explicit `owner-session` -> `pub-B`), retired `pub-A` rejection, malformed `seq: -1` recovery, untagged rejection, and `""`/`" "`/`" x"`/`"unannounced"` rejection while `Locked`.

---

## 3. PR #133 (`codex/neon-b03c`) — D-57 Settings Load Ordering & Single Ownership

- **Base**: `286b8f4982982a9fb4a27238702b12541f5fd26b`
- **Files**: `crates/softlock-app/src/ipc/bridge.ts`, `crates/softlock-app/e2e/b03b.spec.ts`
- **Root cause fixed**:
  - Previously both `refresh(gen)` and `apply(dto)` launched `loadSettings(gen, eventGen)` on startup, creating 2 concurrent `get_settings` calls sharing the same `eventGen` so an older `transparent` response resolving after a newer `opaque` response overwrote authoritative settings.
  - Removed the duplicate `loadSettings` call from `refresh(gen)` so `apply(dto)` is the sole owner of settings loading. Added monotonic `settingsReadId` fencing incremented on `subscribe()`, every `loadSettings()` launch, `apply()` transitions out of `Unlocked`, `saveSettings()`, `acceptOnService()`, and `failClosed()`, gating both completion and error paths by `readId === this.settingsReadId` + active session/event generation.
- **Red-to-green evidence**:
  - Before (`286b8f4`): `orderC1.mjs` showed `pending 2 false`, `new 2 true (Opaque cover)`, `late 2 true (See-through cover)` (duplicate initial call + stale overwrite).
  - After:
    - `orderC1.mjs` (verbatim): `pending 1 false`, `new 1 true (Opaque cover)`, `late 1 true (Opaque cover)`, `lost 1 false`, `reconnect 2 false`, `failure 2 false`, `disconnected late 3 false` (**PASS**).
    - `npm.cmd run check`: **0 errors**.
    - `npm.cmd run build`: **PASS**.
    - `npm.cmd run test:e2e -- --workers=1`: **39/39 PASS** (including permanent `D-57 (orderC1)`, `D-57 (pending11)`, `D-57 (states10)`, `D-58 (dirty10)`).
    - `review/b03a.test.mjs` & `review/review.test.mjs`: **PASS**.
    - `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**.

---

## 4. Disposable Windows Qualification Infrastructure Status

- Checked local environment (read-only, no policy bypass, no changes to owner production install):
  - `ElevatedAdmin=False` (current agent shell is non-elevated; account is a member of `BUILTIN\Administrators` under UAC split token).
  - `WindowsSandbox.exe`: **Present** (`C:\Windows\System32\WindowsSandbox.exe`), usable for isolated `.wsb` disposable Windows qualification once launched by the owner/elevated context.
  - Hyper-V `vmms` service: **Not enabled/present** on this host.
- **Next gate**: Upon Astra's independent acceptance of PRs #134, #132, and #133, immediately establish `codex/r10-combined` preserving full `v0.1.11` and all 4 PR histories, resolve shared `App.svelte` / `bridge.ts` / `e2e` conflicts, run full combined verification, and build the immutable x64 qualification payload + MSI per `docs/testing/R10/ALPHA.md`.
