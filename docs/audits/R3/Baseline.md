# R3 · Integration baseline
12 December 2026 · Read-only verification. [Remote and local evidence](Evidence/baseline.txt) · [GitHub comparison](https://github.com/whyarealltheuserstaken/softlock/compare/26178c7ba1d819e74dd8e300b025796d2f3ba266...05dfb699e53a58efcfe9742944f1c212a36babc6)

|Reference|Result|
|---|---|
|Remote HEAD, main, local main and origin/main|26178c7ba1d819e74dd8e300b025796d2f3ba266 · 0.1.10|
|Shipped feature commit|f9fd6c4a3d6377e5844a201c952d795efd58b917|
|[Latest release](https://github.com/whyarealltheuserstaken/softlock/releases/tag/v0.1.11), tag v0.1.11 and feat/apple-hig-ui-revamp|05dfb699e53a58efcfe9742944f1c212a36babc6 · **R3 base**|
|Pinned Git tree|08e5cd67672776de6edaec43b0f14b40d5a1ec2b|
|Left/right count main…tag|0 / 2 · ancestry check exited 0 · 24 files differ|

Verified via remote refs, GitHub release metadata and a separate bare clone. The shared checkout was clean. Recomputed all installed hashes and matched each to the R2 distribution evidence. [PE details](Evidence/versions.json) · [release record](Evidence/release.json). R2 matched the MSI payload rather than relying on version strings. This does not prove the loaded service process version or a reproducible build. R3 does not rerun R2's real executable tests.

## Proposed integration, pending approval
1. Treat the full release SHA as an immutable review base, independent of the moving feature branch. Keep current checkout, index, untracked files and other branches untouched. Use a separate clone for any authorized implementation. Each new task starts from the reviewed integration tip and records its parent and merge base. Never auto-stash, reset, force-push or move a release tag.
2. After authorization, refresh refs in isolation. If still identical, open a dedicated ancestry-only review from the exact release tip toward main. No UX work in that review. Prefer an ordinary merge commit retaining both release commits, or a policy-permitted fast-forward after review. No squash or rebase of shipped history. Until that lands, independent review branches may be based on the exact tag after approval. Do not submit an app fix whose diff silently includes the 24 release files.
3. If main moved, check both ancestry directions. Already contains release → validate functionality and use that descendant. Diverged → dedicated reviewed reconciliation, resolve each differing path deliberately, preserve both histories. If the feature tip advanced, inspect its delta separately. If tag, release asset or tree differs, stop dependent work and re-baseline. No automatic resolution.
4. Gate with Cargo lockfile, Svelte build and all R2 seam tests, release packaging, fresh-client and upgrade smoke in a disposable lab. Verify tray-only opt-in, existing shortcut, Default OS Lock, PIN confirmation, appearance settings, preview and both overlay layers. Compare config and service protocol versions. A pure ancestry integration must keep the release tree if main is unchanged. For a descendant require a diff with no unexplained behavior loss. Record all four artifact hashes. Do not republish 0.1.11.
5. Roll back a candidate by withdrawing its review branch. For an accepted regression use a separately reviewed revert and preserve newer data and journals. No automatic installer downgrade or secret migration. No branch was created in the shared repository. No PR, merge, installation or authorization was issued.
