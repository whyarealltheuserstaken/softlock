# SoftLock 0.2.0 · unsigned Windows x64 release candidate
Release hold. No production installation or public distribution. Physical qualification is blocked.

The redesigned application provides adaptive navigation, clearer service and protection status, improved keyboard focus and better handling of pending saves and reconnects. Settings recovery now coordinates writers and preserves revisions across interrupted operations. Existing authentication policy remains in place. SoftLock operates within a signed-in desktop and does not provide the guarantees of Windows secure lock.

Target Windows x64 with WebView2. The accepted baseline is 30a1499f7907cf407a3cfda0253cfc26876d97bf. Candidate 91239ab2ecfce1f2758995e0e15c71489c18e907 includes version metadata and a matching About assertion. The installer has the existing upgrade identity. See QUALIFICATION.md for lab checks, rollback, and the single deferred physical session.

Signing remains separate. A maintainer with access to the offline stable minisign key must prove its public half matches STABLE_PUBLIC_KEY in crates/softlock-core/src/updater.rs. Use local signing only. Do not send private keys through chat or store them in GitHub. Establish Authenticode signing and timestamping for all executables before MSI assembly, then sign the MSI. Recheck Windows trust, payload hashes, final MSI digest, detached stable MSI signature and signed stable manifest offline. Repeat qualification on those final bytes. Do not run the dev release workflow.
