# R11 independent evidence · Codex · 2026-12-16 PST
[Corrections](../../development/assignments/R11.md) · [Lab gates](../R10/ALPHA.md). Exact GitHub API pull heads and completed successful workflow run IDs. Rechecked by git ls-remote. All descend from v0.1.11 05dfb699e53a58efcfe9742944f1c212a36babc6.

|Review and SHA|CI|Universal|MSI|Hardware|OS lock|
|---|---|---|---|---|---|
|[130](../../development/reviews/PR130-07.md) d30303cc6c2e13f06599e2bdb8561bc962a69bf7|49724643675|49724643596|49724643588|49724643771|49724643641|
|[132](../../development/reviews/PR132-05.md) 7031066d76e62dd652f65b590dcdebf1ec9147bc|49458618089|49458618014|49458618075|49458618004|none reported|
|[133](../../development/reviews/PR133-02.md) 886c31fb0ef63b4716c8d60b1a4c4c725a98bea0|49459058588|49459058541|49459058475|49459058555|none reported|

[Windows job](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49724643675/job/153176206635) passed symlink fixture D-38, refusal and D59. Repeat on combined candidate. D-47 jobs 153176206672 and 153176206682 include passing arming samples around 41 ms. Repeated log lines aren't independent. Preserve prior 571 ms outlier. Need matched baseline and candidate repetitions on same Windows images with strict 500 ms gate. Workflow titles do not establish physical coverage.

## Reproduction
Use disposable source clones on Windows x64. npm ci --prefer-offline --no-audit --no-fund and npm run build in crates/softlock-app on each passed. Edge Playwright with original config extended by use.channel msedge, webServer.reuseExistingServer false. npm run test:e2e -- --config actual.config.ts --workers=1 e2e/outcomes.spec.ts on 130 passed 10/10. Substitute e2e/b03b.spec.ts on 132 and 133 for 8/8 and 10/10 including responsive and axe checks.

Copy linked mjs files into app folder and create captures at checkout root. Run node on each file individually. Production bundle with mock IPC only.
- 132 R10 epoch10.mjs passed A, B, obsolete A, malformed C, recovery B2, untagged. [epoch11](epoch11.mjs) FAIL. After B3 Locked, whitespace publisher seq 1 unlocked UI and B4 remained ignored. Expect B4 authoritative.
- 133 R10 states10 and dirty10 passed. Only Unlocked enabled Lock. Dirty retained Opaque and original shortcut with zero saves. [pending11](pending11.mjs) FAIL while settings pending at 300 ms. Expected unavailable settings and disabled Start. [Observed](pending.png).
- 130 cargo fmt --all -- --check passed. cargo test --locked -j2 -p softlock-app --lib d54 passed 1/1. cargo test --locked -j2 -p softlock-service --test seam2 passed 39/39. Copy [restart11.rs](restart11.rs) to crates/softlock-service/tests then cargo test --locked -j2 -p softlock-service --test restart11 -- --nocapture. FAIL before=2 after=1 equal_document=false. Temporary config only. In-process Authority reloaded through load_existing_config as in windows.rs. No SCM restart or reboot. Preserve equivalent coverage when the startup loader changes.

No combined SHA, executable, installation, hardware or public approval. Hyper-V inventory access denied. No installed application interaction.
