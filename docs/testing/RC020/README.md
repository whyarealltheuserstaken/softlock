# RC020 · packaging-only record · 22 December 2026 PST

Active development closed. Release hold unchanged. Owner authorized packaging only. No installation on the working computer, physical qualification, updater publication, tag or main merge. The unsigned lab build can replace production SoftLock. [Notes](RELEASE-NOTES.md) · [Deferred qualification and rollback](QUALIFICATION.md) · [Manifest](manifest.json) · [Checksums](SHA256SUMS.txt).

## Immutable inputs

- Independently accepted hosted baseline 30a1499f7907cf407a3cfda0253cfc26876d97bf, tree a5feda46c3a5656f7259be4d0a61aebb43b84d7a. [Neon](../../development/reviews/RC-VERIFY-neon.md) covers that source only.
- [#136](https://github.com/whyarealltheuserstaken/softlock/pull/136) 4be58956fdd085330735d46055a972214aedac42 remains the main integration draft.
- [#137](https://github.com/whyarealltheuserstaken/softlock/pull/137) CI-only draft codex/package-0.2.0 91239ab2ecfce1f2758995e0e15c71489c18e907 tree a3427f7d14c51f8b93c2c75f9016ae3bcf815d7d. Parent #136. Six-file delta limited to workspace and ten Cargo.lock workspace records, Tauri version, private npm package and lock roots, and exact About assertion/comment. No dependency upgrades, product logic or fixture rewrites. Git diff --check clean. Author verification, independent packaging signoff pending. Never merge both drafts independently.
- Original artifact root SoftLock-Closure/RC-0.2.0-91239ab. SoftLock-0.2.0-x64.msi SHA-256 2BD7F33F45854456850E2E18873354505E5C8849865E44B516A685A66E7905B3. Sibling SoftLock-0.2.0-91239ab-UNSIGNED.zip SHA-256 FBDC72024427BEB75A8ED0A2309A4B6B8353BEFD0DE45EA63F7FB94693E5361C. Verify archive against this independent digest before extracting. Verify.ps1 checked all 18 entries before and after extraction. Existing viewer and older MSI preserved separately.

## Local evidence · Codex

Fresh worktree. npm ci --prefer-offline --no-audit --no-fund, npm run build, npm run check (zero errors, 50 warnings). Previous Edge adapter config from Closure, workers=1, no reused server. An interrupted runner ended at 3/54. Fresh run 54/54 including exact 0.2.0 About and accessibility checks, simulated IPC. Temporary config removed from the worktree. Cargo fmt passed. cargo test --locked -p softlock-core 147 pass including 5 updater tests with test keys, softlock-service --test seam2 --test d14_durable_config 39+10 pass. No stable key proof.

Existing target produced E0463 missing tauri. Clean target succeeded without code changes. Use new CARGO_TARGET_DIR with cargo build --release --locked -j3 -p softlock-service -p softlock-lockhost -p softlock-broker -p softlock-app --features softlock-app/custom-protocol. Existing unused dependency warning. Five frontend asset keys in executable. File product version 0.2.0 on app, other three PE product version fields blank. SOFTLOCK_RELEASE_SCAN_DIR pointing to final bin, cargo test --locked -p softlock-lockhost --test release_binary -- --nocapture product_release_binaries passed four files.

[WiX procedure](Package020.ps1) adapted from Closure using original product.wxs, reviewed product names and WiX 5.0.2 tools directory. No native product launch. Decompiled per-machine MSI version 0.2.0.0, upgrade family retained, four x64 binaries extracted and SHA-256 matched. WIX1060 custom table warnings for CloseApplication and ServiceConfig. Authenticode NotSigned on all five. Packaging helper stages binaries only. Copy dist, notes, qualification, verification and packaging scripts alongside output and regenerate relative SHA256SUMS for the final archive, excluding extracted payload, decompiler output and debug files. Rebuilds require fresh hashes.

## Hosted verification

Versioned head all six workflows successful at final attempt. CI 51177270831, MSI 51177270901, OS lock 51177270946, journal 51177270890, Universal 51177270787, hardware 51177270842. Jobs 158062402584 and 158062402825 recorded 46 service arming observations 41–44 ms within 500 ms. Jobs 158062264673 and 158062265243 each passed two installer tests on CI-built packages. Exact local installer remains uninstalled.

RC020-01 · OPEN test reliability concern, Windows 2025 job 158062414591. Non-physical restore drill in tests/hardware/windows/run.ps1 expected successful one-entry snapshot cleanup. restore.ps1:337 reported pending.json absent during final removal. No product failure or cause established. Failed-jobs-only retry 158066305557 passed 10, skipped 6. Preserve original failure and check for recurrence before promotion. No assertion change. No physical evidence.

## Signing handoff

Follow [stable instructions](../../RELEASING.md) only on release authorization. Neither minisign nor signtool was on PATH. Maintainer must verify offline stable key custody and Windows signing identity. No private key transfer. Require timestamped Authenticode, renewed payload checks, detached MSI and manifest signatures verified against embedded stable trust, updater checks on final bytes and fresh hashes. Never use dev-latest. No updater manifest generated. Physical hold applies even after signing.

Final check 2026-12-22 14:14 PST. #136 all six completed successfully. CI 51176589894, MSI 51176590397, OS lock 51176589817, journal 51176590207, Universal 51176589897, hardware 51176589849. Git ls-remote confirmed both draft heads and unchanged main 26178c7ba1d819e74dd8e300b025796d2f3ba266. Git merge-base confirmed accepted ancestry. No promotion.
