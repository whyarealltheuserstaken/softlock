> **R6 · [Independent runs, probes and captures](R6/README.md) · [Build gates](R6/BUILD.md). No owner testing scheduled.**

# R4 evidence register
Windows x64, Rust 1.100.0 MSVC, Node 26, Edge 159. All builds v0.1.11 development. See [owner procedure](Windows.md), [index](../development/INDEX.md) and [review records](../development/reviews/). No release or physical pass inferred from browser checks.

|ID and scope|Commit and procedure|Expected → observed|
|---|---|---|
|T1 executable frontend with simulated Tauri transport|ffcdb65, npm ci and npm run build in crates/softlock-app. Copy docs/audits/R2/evidence/r2.mjs there and run node r2.mjs OUT with an existing OUT/evidence outside checkout.|Conservative unknown, no delayed display → false on and stale synthetic display, [red](evidence/R4-red.json). This is the release tree plus docs. The inherited scope string says main.|
|T2 adapter regression|ebaa88c then 98577aa. Same build, copy regression/status.mjs to app root and run node status.mjs OUT. Test requires Edge and free local port 41927.|96 combinations of six widths, two themes and eight states. Correct labels and guarded actions, no sample values, synthetic result hidden after state change, ordinary reveal 1 → 0, stale snapshot ignored, 20 reconnects → passed [review](evidence/SL-01-green.json). Reconnect checks measure visible state, not native subscription count.|
|T3 frontend and accessibility|98577aa. npm run check and npm run build. Copy regression/qa.config.ts to app root then npm run test:e2e -- --config qa.config.ts. One worker and Edge on port 14287.|0 errors, 2 existing Wizard initial-state warnings. Build passed. 28/28 passed including keyboard, automated axe, mock adapter and cancellation.|
|T4 Rust core and integration|cargo test --locked -j1 -p softlock-core --features test-support on ebaa88c and ac03ce6. cargo test --locked -p softlock-service --test seam2 on unchanged service at intake.|220 core tests passed, 39 seam tests passed. Earlier unrelated QA outputs triggered name_guard. Keep harness output outside source and remove temporary runner copies from test clone after use.|
|T5 UI component/visual accessibility|4de106f in review directory, node review.test.mjs (test port 5197 override), svelte-check --tsconfig ./tsconfig.json and Vite build.|30 width/theme/text combinations and 27 route sizes, automated axe samples, Escape and return focus, preview, conflict and setup passed. 0 warnings. [Home](evidence/Home.png) · [Appearance](evidence/Appearance.png) · [Compact](evidence/Narrow.png). Manual visual review, no pixel baseline.|
|T6 native app|cargo test --locked -j1 -p softlock-app --lib. See SL-01 review 2.|Windows build and projection tests required before approval.|
|T7 real service, security, installer, manual owner, agent and hardware|No R4 deployed candidate. Use Windows.md on authorized equipment.|BLOCKED. Guard and PIN tests above simulated only. No commercial qualification.|

Commands use disposable clones. Do not commit generated test results or temporary harness copies. Deliver sanitized data under docs/testing/evidence. Retain historical failures by ID.

T5 repeated at 5a5f609, pass. Compact label checks extended. T6 final 3d8d3cb compiled, 25 passed and 1 fixture failure. Release control 05dfb69 had identical fixture failure. [Details](../development/reviews/SL-01-02.md).

[R5 independent follow-up and failing regression harness](R5.md) · [Hardware-only checklist](Windows.md)
