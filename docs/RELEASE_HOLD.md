> 2026-12-22 14:14 PST · Packaging only completed. Unsigned 0.2.0 candidate 91239ab on draft #137 descends from #136. Both 6/6 hosted workflows successful at final attempt. RC020-01 restore drill failure retained after retry. See docs/testing/RC020/README.md for hashes, signing and future qualification. Active development closed. Physical hold and installation, merge and publication restrictions unchanged.

# SoftLock 0.2.0 · draft release notes

SoftLock keeps a signed-in Windows desktop available to trusted automation while restricting walk-up interaction. This update reorganizes Home and Settings, improves keyboard navigation and makes unavailable protection information explicit. It preserves newer drafts when replies arrive late, reports rejected saves more accurately and improves settings recovery after interrupted writes. SoftLock is distinct from the Windows secure lock screen. Physical protection and recovery on this build remain unqualified.

Target Windows x64 desktop with WebView2. No certified Windows client or hardware matrix yet. The production installer is unavailable. Do not install the lab package on a working machine.

## Release decision RC-HOLD-01 · 22 December 2026

Active development closed. Owner permits hosted evidence only. [Draft #136](https://github.com/whyarealltheuserstaken/softlock/pull/136) preserves [#135](https://github.com/whyarealltheuserstaken/softlock/pull/135) and review history. Retain both parents in a future merge. Recheck main ancestry and required checks before acting. No auto-merge, squash, rebase, version bump, tag or publication. Final merge and publication need explicit owner approval after qualification.

Choose 0.2.0 for the next release. The new desktop experience and persistence behavior warrant a pre-1.0 minor increment over a patch. A 1.0 stability commitment is premature. This is a decision about the next version, with no change to accepted code or package identity.

| Frozen record | Git object |
|---|---|
| v0.1.11 | 05dfb699e53a58efcfe9742944f1c212a36babc6 |
| Accepted hosted source | 30a1499f7907cf407a3cfda0253cfc26876d97bf |
| Accepted tree | a5feda46c3a5656f7259be4d0a61aebb43b84d7a |
| [Neon RC-VERIFY](development/reviews/RC-VERIFY-neon.md) | 20f79dfaa7ea8e8556ae6aa28c7d699de2f7f1c1 |
| Documentation integration before closeout | 9cff297b12ef1ed2842f37d7b7d4810e0248412d |

Use the full source object and tree above for reproduction, never a moving branch. [Evidence](testing/Closure/README.md) covers six successful workflows on that source. PR checks are separate. RC-VERIFY closed PASS WITH CONCERNS. D-14 including migration interruption, D-56/57 session ordering, D-39 isolation and D-60 CI accepted in scope. D-38 hosted fixture passed. D-47 hosted timing passed with the 500 ms limit intact. D-61 hosted journal passed. Physical return and all [ALPHA](testing/R10/ALPHA.md) hardware and installer obligations remain open. Prior records of pending independent review are superseded.

## Preserved artifacts

Under the original lab root SoftLock-Closure keep Offline-30a1499 intact for visual use only, with [viewer checksums](testing/Closure/VIEWER-SHA256.txt). Lab-30a1499 contains the 0.1.11 app, service, broker, lock host, frontend, [manifest](testing/Closure/manifest.json) and [checksums](testing/Closure/SHA256SUMS.txt). Unsigned 0.1.11.1 MSI shares production upgrade identity. Keep isolated. Archive SoftLock-30a1499-LAB-ONLY.zip SHA-256 4C6E9ADFB4B8D218FF2241B62AF0CCDD323C42AB4ECB7325501656EC6B3AFDDF. Verify the archive before extraction, then run Verify.ps1 inside the extracted lab directory. No hosted installation result proves these exact local bytes.

## Future release operator · blocked

1. On a separate reviewed commit align workspace Cargo.toml, Cargo.lock, Tauri configuration and all visible version metadata. Review the delta against frozen source, repeat all six workflows and production UI tests on that exact commit. Never retag the lab build.
2. Follow [RELEASING](RELEASING.md) on clean Windows x64 with locked dependencies, Node 22 and WiX 5.0.2. Build the UI before the four binaries with custom protocol. Record SHA, tree, tools, lockfile hashes and embedded assets. Scan for test markers. Confirm the broker is included. Stop on any failed command.
3. The [dev workflow](../.github/workflows/release-dev.yml) publishes dev-latest on dispatch or a dev tag. Do not trigger it. Stable signing is local. Verify control of the offline private key corresponding to STABLE_PUBLIC_KEY in updater.rs using a signed harmless sample. Key custody is unverified. No secrets in CI or records. Resolve Windows Authenticode publisher identity and timestamping separately from updater signatures. Sign binaries before packaging, then sign the MSI before hashing. Verify Windows trust with Get-AuthenticodeSignature. Extract the final MSI with WiX and compare all four payload hashes to the signed binaries.
4. Use the stable recipe for MSI 0.2.0.0. Generate the detached minisign MSI signature and stable manifest with final URL, version, digest and signature. Sign the exact manifest bytes. Verify both with minisign -V -P using the embedded stable public key and -m for each file. Check the updater accepts the intended version in isolation. Generate fresh SHA256SUMS for all distribution files. Preserve signatures and build evidence. Any subsequent byte change invalidates affected evidence.
5. When authorized, lab staff first qualify final bytes on disposable Windows using [LAB](testing/Closure/LAB.md), substituting the new verified filename and digest. Include clean install, reboot, settings, service interruption, removal, v0.1.11 upgrade and interrupted rollback on separate checkpoints. On failure halt deployment, retain redacted logs, restore the pre-install image including configuration and permissions, verify original service, settings and authorized return. Never overwrite credentials or assume in-place downgrade works. Keep distribution paused until rollback is demonstrated.
6. One future owner session only after lab success and owner reopening. Use a restorable physical test client with recovery operator. Follow the hardware section of LAB for ten cycles, failed and cancelled authentication, physical input, all displays, authorized automation, sleep, recovery and restoration. Record exact hashes, OS, hardware and redacted expected versus observed outcomes. Stop immediately on false status, input leakage, missing screen or failed return. Restore the known-good image. No owner testing now.
