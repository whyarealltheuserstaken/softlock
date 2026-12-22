# RC-VERIFY Independent Review — Neon

- **Date**: 2026-12-21 / 2026-12-22
- **Reviewer**: Neon (independent review of Astra's integrated combined candidate)
- **Frozen Combined Candidate**: `30a1499f7907cf407a3cfda0253cfc26876d97bf` (`codex/closure-rehearsal`, Draft PR #135)
- **Tree SHA**: `a5feda46c3a5656f7259be4d0a61aebb43b84d7a`
- **Documentation Baseline**: `2741cf47cdbc69ea8f331fea1b184ab1606af817` (`docs/development/reviews/Closure.md`, `docs/testing/Closure/README.md`)
- **Verdict**: **PASS WITH CONCERNS (Release Candidate Accepted for Hosted-CI Scope; Physical Qualification Explicitly Blocked per Owner Directive)**

---

## 1. Ancestry & Git Integrity Verification

Verified via `git merge-base --is-ancestor <sha> 30a1499f7907cf407a3cfda0253cfc26876d97bf`:

| Required Ancestor | SHA | Result |
|---|---|---|
| Release `v0.1.11` | `05dfb699e53a58efcfe9742944f1c212a36babc6` | **PASS (`True`)** |
| PR #130 (SL-01 / D-59) | `201f8cac893234f19580f67c9b19a981ada81665` | **PASS (`True`)** |
| PR #134 (D-14 / D-60) | `a05cbcd5c2d6d18f1070d6e51e590f54d70c1ecc` | **PASS (`True`)** |
| PR #132 (D-56) | `1fa4b4abb7f2b3ade3e9b5e59827013dca2831b6` | **PASS (`True`)** |
| PR #133 (D-57 / B-03C / D-39) | `0fe8c1ad2b5e902ef2a7125275a0865f9a93fccd` | **PASS (`True`)** |

---

## 2. Independent Code Review of Astra's Integrated Corrections

Inspected exact diffs for `4ba52aa`, `b4b2c29`, `c0a6e1d`, `9adc6b6`, `8ad9957`, `e298b4a`, and `30a1499`:

1. **D-14 Crash Recovery & Ownership (`9adc6b6` — `crates/softlock-service/src/authority.rs`)**:
   - **Startup ownership required**: `load_existing_config` now sets `self.durable_authority_lost = true` and returns without repairing or loading if `acquire_config_dir_lock(&dir)` fails.
   - **One-use confirmation consumed before durable rejection**: `let confirmed = role == Role::App && std::mem::take(&mut self.confirmed_sensitive);` runs before lock/authority/conflict checks in `PutConfig`, preventing an unused confirmation from remaining armed after a rejected write.
   - **Prior-revision baseline mirror seed**: Before exposing the first compatibility projection on a virgin store, `persist_config_record` atomically seeds `config.state.bak.json` with `(prev_revision, prev_toml)`, allowing deterministic recovery to `(revision=1, prior doc)` if the process exits before the first primary commit.
   - **Boundaries preserved**: No credential migration, no authentication policy change, original `config.toml.orig` preserved, symlink/reparse checks retained.

2. **D-56 Same-Sequence Trusted Retry (`30a1499` — `crates/softlock-app/src/ipc/bridge.ts`)**:
   - `trustedRetry` requires ALL four conditions: `options.trustedEstablish && known && this.view.state === "Unknown" && dtoKey === this.lastSeqDtoKey`.
   - Contradictory duplicate snapshots (`dtoKey !== this.lastSeqDtoKey`) and untrusted ordinary events (`!options.trustedEstablish`) still fail closed / are rejected.

3. **Integration Conflict Resolution & Security Hygiene (`c0a6e1d`, `e298b4a`, `b4b2c29`, `8ad9957`)**:
   - **No live-region PIN disclosure**: `role="status"` removed from `<div class="sl-revealed-pin" data-testid="revealed-pin">` in `StatusHomeView.svelte`.
   - **#130 receipts & PIN/save lifecycle preserved**: `onPinEdit` advances `pinInputGen` and clears `pinSavedMessage`; `{#if saveSuccessVisible}` restored in `App.svelte`; `lock()` fenced by `ownerEventGen`; `loadSettings()` error fails closed when `!settingsLoaded`.
   - **Offline build identity**: `effectiveAppVersion = builtAppVersion || view.update.currentVersion || "Unavailable"` displays real built version `0.1.11` offline.

---

## 3. Independent Hosted GitHub Actions Verification

Queried GitHub Actions directly via `gh run list --commit 30a1499f7907cf407a3cfda0253cfc26876d97bf`:

| Workflow | Run ID | Status | Conclusion |
|---|---|---|---|
| CI | `50929585923` | `completed` | **success** |
| Universal | `50929586027` | `completed` | **success** |
| OS lock fail-closed | `50929585956` | `completed` | **success** |
| MSI installer | `50929585879` | `completed` | **success** |
| Settings journal | `50929585816` | `completed` | **success** |
| Windows hardware suite | `50929585848` | `completed` | **success** |

---

## 4. Independent Local Execution on Detached `30a1499`

### Rust & D-14 Probes
- `cargo fmt --all -- --check`: **PASS**
- `cargo test --locked -p softlock-core --test name_guard`: **4/4 PASS**
- `cargo test --locked -j2 -p softlock-service --test d14_durable_config`: **10/10 PASS**
- `cargo test --locked -j2 -p softlock-service --test seam2`: **39/39 PASS**
- `cargo test --locked -p softlock-app --lib -- --skip a_symlinked_config_file_is_not_read`: **31/31 PASS** (parallel D-39, D-50, D-54, D-59; D-38 symlink fixture verified on hosted Windows CI job `157226396696`, skipped locally due to non-admin symlink privilege)
- Verbatim D-14 probes:
  - `boundary11.rs`: **PASS** (`ack=2 state=2 restart=2 same_doc=true`, `stale_accepted=false`)
  - `lossC1.rs`: **PASS** (`ack=2 missing=2 corrupt=2 second_authority_applied=false`)
  - `process_c2.rs`: **PASS** (`double_accept=0/12`)
  - `mirror_c2.rs`: **PASS** (`applied=false ack=2 restored=2 both_invalid=1 same=true`)
- Disposable scratch-clone crash recovery (`inject.py` -> `crash_c3.rs` on fresh clone of `30a1499`):
  - `cut=first revision=1 pending_visible=false subsequent=Applied` — **PASS**
  - `cut=projection revision=2 pending_visible=false subsequent=Applied` — **PASS**
  - `cut=primary revision=3 pending_visible=true subsequent=Applied` — **PASS**
  - `cut=rollback revision=3 pending_visible=true subsequent=Applied` — **PASS**
  - `cut=undo revision=2 pending_visible=false subsequent=Applied` — **PASS**

### Frontend, UI Probes & Reproducible Artifact Hashes
- `npm.cmd run check`: **0 errors**
- `npm.cmd run build`: **PASS**
- Reproducible SHA-256 verification against `docs/testing/Closure/SHA256SUMS.txt`:
  - `Cargo.lock`: `F197B708E6AFC494321F850F5799CD806888810FDD43AB4E757221715794AE93` — **EXACT MATCH**
  - `package-lock.json`: `55D7CDBF752E6960A8E7304E26EC4FB7CB8345A1FB44EB8EF23E57B4802CD0D8` — **EXACT MATCH**
  - `index.html`: `FAB210D379A197BB4775FDFBF98D3B063B6DDBFC08AE828C91C9162C5B046F8F` — **EXACT MATCH**
  - `core-BUhCcD2K.js`: `BD9612A6A3F9B04EB26FC2F333F1DDE54B6C0796CB515B6DFBC30AAC2DB7D176` — **EXACT MATCH**
  - `event-Cs6lN1fb.js`: `E60634DDBF981CC8FFB7E36960744B3C73F7F59F1F7C46D0C5798708B99772B0` — **EXACT MATCH**
  - `index-8ucyEIKU.css`: `04D285F288BB458FCDDA9D7BD83A5CD8A25366E5CB903910E2B74A59A6334420` — **EXACT MATCH**
  - `index-D8AFWfmd.js`: `F18B6999152F1A17D711BA7FB95636C3DF360980A6AD2DFE15710A3E1162C068` — **EXACT MATCH**
- Verbatim UI probes against built production bundle:
  - `session.mjs`: **PASS** (`B` -> `obsolete` ignored -> `after rejected event` `C` -> `retry` `C` -> `invalidated` `Protection unknown Unavailable false`)
  - `save.mjs`: **PASS** (`old save` retains `Opaque cover` and `lock` disabled for unsaved draft)
  - `orderC1.mjs`: **PASS** (`pending 1 false` -> `new 1 true (Opaque cover)` -> `late 1 true (Opaque cover)` -> `lost/reconnect/failure/disconnected late` all `false`)
- Playwright E2E (`npm.cmd run test:e2e -- --workers=1`): **54/54 PASS** (all `b03b.spec.ts`, `outcomes.spec.ts`, `smoke.spec.ts`, and `status.spec.ts` suites green).

---

## 5. Remaining Release Requirements & Open Gates

- **Physical qualification remains explicitly BLOCKED** (as directed by the owner: hosted CI only for RC-VERIFY). Open physical/lab items retained from `docs/testing/Closure/LAB.md` and `docs/testing/R10/ALPHA.md`:
  - Physical multi-monitor lock/unlock, real keyboard/mouse hook restriction, real Windows Hello / PIN / password return, real WTS session transitions, power/lid/sleep behavior, and real `v0.1.11` upgrade/rollback on a disposable physical/lab Windows host.
  - Code-signing and official release versioning (current local lab MSI `7001CA4991E92BFDC5DB355A3DA5A660C577AAB53EC6CF545D2322234D168B3F` is unsigned `0.1.11.1 lab MSI only` and shares upgrade identity with production — do NOT install on owner's working machine).
- **Next steps with Astra**:
  1. Reconcile this RC-VERIFY independent acceptance into `codex/r4-integration`.
  2. Prepare the release-candidate `main` integration PR, final version bump (e.g. `0.2.0-rc.1` or owner-selected version), changelog, and release notes — holding merge to `main` and public release until owner authorization and any required signing/physical disposition.
