# R11-C1 independent review · Codex · Windows x64 · 2026-12-16 PST
[Neon corrections](../../development/assignments/R11-C2.md) · [qualification](../R10/ALPHA.md). git fetch and ls-remote verified pull heads. All four descend from 05dfb699e53a58efcfe9742944f1c212a36babc6. 134 contains 130. 133 contains c1e306ff4cf5ee9494a1c37fdb2f419e7bfe2c7e. GitHub Actions exact-head run IDs below. All reported runs succeeded except 134 CI.

|PR|SHA|CI|MSI|Hardware|Universal|Other|
|---|---|---|---|---|---|---|
|130|201f8cac893234f19580f67c9b19a981ada81665|49930026975|49930026912|49930027113|49930027072|OS lock 49930026898|
|132|4207dbe974f0db39eb6abe79ac41049425e19019|49930890387|49930890067|49930890216|49930890040|—|
|133|286b8f4982982a9fb4a27238702b12541f5fd26b|49931502000|49931502063|49931502025|49931501955|—|
|134|06aca171a183304e66016346b80aea8e0f242dd9|[49930536273](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49930536273) failed|49930536195|49930536200|49930536224|OS lock 49930536177, journal 49930536194|

## #130 PASS WITH CONCERNS · D-59
Compared with d30303c. owner.rs validates IsWindow before unchanged-chord shortcut, keeps deliberate zero-HWND outcome distinct from registration success, invalidates stale handles and clears state on destruction and teardown. Contrary to the implementation log, thread ID validation still follows the shortcut. Shared mutex and Drop guard cover all four test globals on unwind. The guard resets globals, not all native resources on panic. Worker join result ignored. [Windows job](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49930026975/job/153891166694) passed restoration, cross-thread, initial state and D59 tests including mandatory WTS subscribe, swap, refusal and unsubscribe. Accept for development. Test actual session event delivery, owner loss versus startup and panic cleanup in a disposable session before personal use. No local registration against owner desktop.

## #132 REQUIRED CHANGES · D-56
Compared with 7031066. Production frontend + mock IPC, Edge. Original epoch11 passes including obsolete, whitespace, untagged and valid low-sequence restart. [epochC1](epochC1.mjs) also rejects empty and space-prefixed IDs. Failure on a new canonical but unannounced publisher. B3 Locked → unannounced seq 1 Unlocked → B4 Locked stays Unlocked with Lock enabled. Fixture service-version label “blank” on that row refers to the unannounced identity. bridge.ts still retires an active publisher on payload shape alone. Native emission unproven. Establish session provenance before accepting replacement.

## #133 REQUIRED CHANGES · D-57
Compared with 886c31f. pending11 passes and dirty10 retains Opaque, original shortcut, disabled Start and zero writes. [orderC1](orderC1.mjs) logs two initial get_settings calls. Resolving newer Opaque then older Transparent changes Ready to See-through. Expected Opaque. refresh and apply each launch loadSettings with the same event generation. Disconnect, pending reconnect, failure and late response after disconnect keep Start disabled. Preserve D-58. No redesign requested.

For both UI clones use [R11 setup](../R11/README.md), npm ci and production build. Run b03b.spec.ts with Edge and one worker. 132 passed 8/8, 133 passed 11/11. Copy mjs into crates/softlock-app, create captures in checkout root, run node individually. orderC1 is an observation probe. No real protection or service claims.

## #134 REQUIRED CHANGES · D-14 and D-60
Compared with 201f8ca. Windows service test clone. Copy each rs probe to crates/softlock-service/tests. Run cargo test --locked -j2 -p softlock-service --test NAME -- --nocapture for each stem. seam2 39/39, d14_durable_config 4/4, R11 restart11 1/1. Clean restart restores the acknowledged pair. Single-authority conflict and missing directory rollback pass.
- [boundary11](boundary11.rs) FAIL. Hold config.toml read-only without delete sharing during second save. Real Windows state replacement succeeds, TOML replacement fails, Invalid and memory rollback correct. Disk JSON revision 3, last acknowledged revision 2. Recreating Authority from unchanged TOML yields same document at revision 1, accepting stale base 1. This tests the intermediate disk state without killing SCM.
- [lossC1](lossC1.rs) FAIL. After revision 2, missing and corrupted records each reload at 1. Second Authority initialized at 1 also accepts stale write. Same-directory model, no assertion that two SCM instances normally run.
- [junctionC1](junctionC1.rs) PASS. Create empty qa-local/fixture and directory junction qa-local/linked pointing to fixture at clone root. Direct junction refused. Leaf symlink, parent chain, permission preservation and crash durability remain unqualified. authority.rs replaces original TOML with a temp file, no explicit original backup or ACL copy. No credential code changed. No proof of rollback compatibility.
- D-60 P0 CI failure, jobs 153892676468 Ubuntu and 153892676557 macOS. Clippy needless_bool at authority.rs:451 after cfg exclusion. Windows 153892676550 passes including D-38 symlink fixture. D-47 jobs 153892676515 and 153892676639 logged 41 and 41–42 ms respectively. Prior 571 ms outlier still requires matched qualification at unchanged 500 ms.

No combined build. Hyper-V Get-VM denied. Windows Sandbox inventory empty, start help blocked by execution policy. No lab installation or native qualification.
