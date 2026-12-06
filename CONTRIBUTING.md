# Contributing

## Open-core boundary

This repository is the free Apache-2.0 core. Planned paid features are never added to this repository. That includes allowlists, rules, fleet management, remote triggers, and the command-line tool.

Do not stub, design, or document those features here. `docs/SPEC.md` records them as out of scope.

## Developer Certificate of Origin

No contributor agreement is required while the maintainer is the only author. A DCO sign-off (Signed-off-by) becomes required once outside pull requests start.

## Continuous integration

Pull requests classify changed files with `.github/ci-path-outputs.sh` (fail closed): only listed macOS, Windows, Linux, and `*.md` paths can skip other platforms; anything else (including new crates, scripts, or unlisted spikes) runs the full matrix. Pushes to `main` always run everything. Required checks aggregate into `ci ok` and `universal ok`, which pass when every needed job succeeded or was skipped.

## Architecture

- `crates/softlock-core`: pure lock state machine, IPC wire types, config schema, pause/encryption/diagnostics policy (no OS calls).
- `crates/softlock-service`: background LocalSystem service and lock authority.
- `crates/softlock-lockhost`: desktop-session lock overlay and physical input guard.
- `crates/softlock-broker`: signed-in user Windows Hello verification broker.
- `crates/softlock-windows`: Windows OS backend (`softlock-macos` and `softlock-linux` are stubs).
- `crates/softlock-app`: Tauri 2 + Svelte 5 settings and setup-wizard UI.

## Tests

Behavior changes at the seams in `docs/SPEC.md` (Testing Decisions) are test-first: one failing seam test, then the code that makes it pass.

- **Seam 1 (core state machine & policy):** `cargo test -p softlock-core --features test-support`
- **Seam 2 (service lock authority & IPC):** `cargo test -p softlock-service --test seam2`
- **Seam 3 (Windows desktop probe & live checks):** `crates/softlock-seam3` and `crates/softlock-service/tests/*_live.rs` on `windows-2022` and `windows-2025`
- **Seam 4 (Settings UI, wizard & WCAG 2.2 AA):** `npm run test:e2e` in `crates/softlock-app`

## Platforms

macOS and Linux are not implemented. Their backends compile, report every capability as unsupported, and the settings app shows the unsupported-platform message on those systems. Design notes for the later phases live in `docs/platforms/macos.md` and `docs/platforms/linux.md`.
