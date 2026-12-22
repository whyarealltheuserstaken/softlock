# R11-C2 independent acceptance · Codex · 2026-12-21 PST
[Neon corrections](../../development/assignments/R11-C3.md) · [C1](../R11-C1/README.md) · [Lab](../R10/ALPHA.md). git fetch plus two ls-remote checks and GitHub API agree. All descend from v0.1.11 05dfb699e53a58efcfe9742944f1c212a36babc6, 134 contains 130. Exact-head completed workflow IDs. All succeeded except marked failures.

|PR|SHA|CI|Universal|Hardware|MSI|Other|
|---|---|---|---|---|---|---|
|130|201f8cac893234f19580f67c9b19a981ada81665|49930026975|49930027072|49930027113|49930026912|OS lock 49930026898|
|132|cd5509782ab352d12a686aa795c3c06ab378714c|50222378370|50222378377|50222378505|50222378324|—|
|133|2eaa212b236464f21c11f2ce8479f3a28f9de8e1|50222853080 failed|50222853088|50222853087|50222853109|—|
|134|80e2e514fde08d51650ca69cab79d665fdece1aa|50221922356|50221922349|50221922407|50221922341|OS lock 50221922344, journal 50221922370 failed|

## 130 PASS WITH CONCERNS
Unchanged D-59 development acceptance. Prior C1 physical gates retained.

## 134 REQUIRED CHANGES
D-60 verified. Linux, Windows and macOS Clippy jobs 154891424815, 154891424861 and 154891424934 passed. Windows x64 local clone. Copy boundary11.rs and lossC1.rs verbatim from R11-C1 and the two rs files here to crates/softlock-service/tests. Run cargo test --locked -j2 -p softlock-service --test NAME -- --nocapture per stem. Permanent d14_durable_config 6/6, seam2 39/39. boundary11 ack/state/restart 2, stale false. lossC1 missing/corrupt 2, stale second authority false. In-process recreation only.
- D-14 [process_c2](process_c2.rs) FAIL. Two independent test processes load the same revision then submit different hotkeys together. Both returned Applied in 12/12 rounds. Expected at most one. authority.rs DURABLE_CONFIG_LOCK only spans one process. This models concurrent authorities, not proof two SCM services normally run.
- D-14 [mirror_c2](mirror_c2.rs) FAIL. Windows denies backup replacement. Applied at 3, primary removed for recovery, mirror restores 2 and overwrites primary. With neither valid, reload gives 1. Acknowledged document changed. Backup updates and original backup errors are ignored.
- Source inspection. TOML first, primary JSON commit second, mirror last. Startup uses primary or repairs from mirror but does not reconcile stale TOML despite comment. First migration interruption before JSON can expose uncommitted TOML. No complete crash matrix, ACL parity, actual reboot or rollback proof. Credential code untouched.
- D-61 P0 [journal job](https://github.com/whyarealltheuserstaken/softlock/actions/runs/50221922370/job/154891264586). Windows 2025 host-death case could not confirm console disconnect or authenticated return. Service reported OsLocked. journal_live.rs:91 reports failed predicate. No conclusion on actual physical coverage or root cause. D-47 Windows seam jobs 154891424865 and 154891424882 report 40–42 ms, matched 571 ms investigation remains.

## 132 REQUIRED CHANGES
D-56 mock IPC. 36/36 Edge suite. [session](session.mjs) FAIL. Trusted B survives obsolete establishment, late response after disconnect stays unknown. During transition to C, unsolicited other publisher increments ownerEventGen before rejection. Current trusted C response discarded, B remains displayed until explicit retry. No native publisher_id or owner-session emitter identified in Rust. Keep untagged native ordering separate. No physical claims.

## 133 REQUIRED CHANGES
D-57 mock IPC. 39/39 Edge suite. C1 orderC1.mjs now single initial read, opaque retained, disconnect, reconnect, failed read and stale completion disabled. D-58 original test passes. [save](save.mjs) FAIL. Hold a transparent cover save, disconnect, reconnect to fresh opaque settings. Releasing old success changes Home to Ready, See-through, Lock enabled. saveSettings increments settingsReadId after await without validating originating session. Preserve prior engineering receipts in integration.
D-39 regression on UI lineage [Windows job](https://github.com/whyarealltheuserstaken/softlock/actions/runs/50222853080/job/154894353517) a_plain_config_file_is_read owner.rs:2173 received None. Shared WALK_PAUSE and OPEN_LIMIT_MS remain in this head. Consistent with previous interference, no proof of production regression. D-38 combined run pending.

UI procedure per [R11](../R11/README.md) in clean Windows clones. npm ci, npm run build then npm run test:e2e -- --config actual.config.ts --workers=1 without filters. Copy mjs to crates/softlock-app, run node per file. Both new assertions repeated against built bundle. No native service. Sandbox template replace __INTAKE__ with XML-escaped absolute path of dedicated read-only input. No network or clipboard. No installation authority.
