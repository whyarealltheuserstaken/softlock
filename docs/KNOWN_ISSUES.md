> **R6 · [Live dispositions and new D-40 through D-47 records](development/R6-MATRIX.md). D-39 verified in test scope. D-8 original cases pass. D-13 reopened. Prior observations retained below.**

# Defect register · R5
[Current dispositions and required tests](development/R5-MATRIX.md) override historical observations below. [R5 evidence](testing/R5.md).
v0.1.11 R2 reconciliation in [audit](audits/R2/Audit.md). R2 order retained. Actual, source, suspected cause and evidence follow each ID. Reproduce via named R2 observation or inspect cited path for source-only risks. Expected result, test procedure and regression requirements in linked assignment. No R4 fix SHA, PR or independent pass at intake. See [live register](development/INDEX.md) for subsequent results.
## D-1 · P0 critical · UNDER REVIEW · [SL-01](development/assignments/SL-01.md)
 Unknown presented as protected, wrong banner and version STILL PRESENT R [actual app](audits/R2/evidence/release-status.jpg) shows on, service not running and 0.1.0. B all 12 unknown rows say on. N/actions.rs:403, A/ipc/bridge.ts:290,349–428,994,1371. SL-01. 
## D-2 · P0 critical · UNDER REVIEW · [SL-01](development/assignments/SL-01.md)
 Tray state and Windows action discoverability PARTIALLY RESOLVED S menu uses Default OS Lock, T smoke.spec.ts:92 verifies resource in fake tray. N/owner.rs:1746 still uses binary mapping, service dependency and no corresponding primary Home choice. SL-01/11. 
## D-3 · P1 major · RELEASED (historical) · [SL-01](development/assignments/SL-01.md)
 Old “Lock for real” wording in tray resource RESOLVED S A/strings/ui.json:3 and T passing exact-text assertion. This verdict covers the label only. docs/USER_GUIDE.md still uses old wording. 
## D-4 · P0 critical · UNDER REVIEW · [SL-01](development/assignments/SL-01.md)
 Last self-check, incomplete event metadata and recovery notices STILL PRESENT S N/owner.rs:865,1543 and S/windows.rs:2638–2710, authority GetStatus. Request timestamp is insufficient health evidence. Actual fallback notice delivery U. 
## D-5 · P1 major · DISCOVERED · [SL-07](development/assignments/SL-07.md)
 Blank flash on startup UNVERIFIED S tauri.conf.json now initially hidden, lib.rs:558–585 conditionally shows. A normal guest launch does not prove flash-free sign-in. 
## D-6 · P0 critical · DISCOVERED · [SL-07](development/assignments/SL-07.md)
 Competing startup registrations PARTIALLY RESOLVED N/actions.rs:387, owner.rs:1950–2055 migrates an existing value, checks both scopes, adds --tray. MSI changes descriptive text. Legacy coexistence and actual opt-out through repair remain U. SL-07. 
## D-7 · P0 critical · DISCOVERED · [SL-04](development/assignments/SL-04.md)
 Wizard first-use gate, invented readiness and encryption STILL PRESENT B [prechecked](audits/R2/evidence/setup-3.png) and [Hello claim](audits/R2/evidence/setup-4.png). A/Wizard.svelte:22–33, bridge.ts:400,1211 and C/controller.rs default. No authoritative Hello probe in the reply. 
## D-8 · P0 critical · CONFIRMED · [SL-01B](development/assignments/SL-01B.md)
 Test lock, rejected Finish and PIN false success STILL PRESENT B [idle reported complete](audits/R2/evidence/bridge-false-completion.png), rejected save closed setup, [failed synthetic set showed saved](audits/R2/evidence/bridge-pin-error.png). A/Wizard.svelte:70–94. No timed unlock should be introduced. 
## D-9 · P0 critical · DISCOVERED · [SL-04](development/assignments/SL-04.md)
 Method offer mismatch, input length, cooldown and fallback messages STILL PRESENT S S/authority.rs unlock_offers and offered_methods, S/windows.rs host message, H/session.rs apply_methods and input limits unchanged in substance. Default Hello-only config still needs migration analysis. SL-04. 
## D-10 · P0 critical · RELEASED (historical) · [SL-06](development/assignments/SL-06.md)
 Green opaque preview and tiny stock type RESOLVED R [current native preview](audits/R2/evidence/release-preview.jpg). S H/overlay.rs:87–101,1000–1065 gates marker to simulated build. C/platform.rs:49–51 navy #0F1726 with white, 100% default. No work to reimplement. 
## D-11 · P0 critical · DISCOVERED · [SL-06](development/assignments/SL-06.md)
 Shared alpha, live prompt readability and preview parity PARTIALLY RESOLVED S H/overlay.rs:411–442,691 now uses separate live text. Preview:875–910,1000 paints one window, no matching independent text opacity. B [inline](audits/R2/evidence/bridge-look.png). Live physical coverage U. SL-06. 
## D-12 · SUPERSEDED · [SL-06](development/assignments/SL-06.md)
 R1 proposed separation of production paint and test marker SUPERSEDED The marker split and HUD already exist. Qualify both display layers in production and tests instead. 
## D-13 · P0 critical · CONFIRMED · [SL-02](development/assignments/SL-02.md)
 Update option overwritten by another save STILL PRESENT B off displayed, true submitted on clock edit. A/ipc/bridge.ts:1320 and cloneSettings. SL-02. 
## D-14 · P0 critical · DISCOVERED · [SL-02](development/assignments/SL-02.md)
 Durability, latest revision at save, fallback defaults and external edits STILL PRESENT S N/owner.rs:348–411, C/config.rs apply, S/authority.rs record_config_result, S/windows.rs startup. No new effective store found. Actual restart loss U. 
## D-15 · P0 critical · DISCOVERED · [SL-03](development/assignments/SL-03.md)
 Confirmation shared across operations REGRESSED S S/authority.rs:622,1294–1370 adds a readable secret to the same confirmation design. Greater consequence. No claim of unauthorized access. SL-03. 
## D-16 · P0 critical · DISCOVERED · [SL-05](development/assignments/SL-05.md)
 Battery, lid, display, heat and network promises STILL PRESENT S S/platform.rs:81–196,720–728 unchanged. [Power UI](audits/R2/evidence/bridge-keep-awake.png). Partial restoration and missing control consumers remain review concerns. 
## D-17 · P0 critical · DISCOVERED · [SL-08](development/assignments/SL-08.md)
 Hardening, takeover and missing telemetry STILL PRESENT S C/controller.rs standard policy and unchanged Windows path. [Protection UI](audits/R2/evidence/bridge-hardening.png), [trigger choices](audits/R2/evidence/setup-8.png). Test device effects before claims. 
## D-18 · P0 critical · DISCOVERED · [SL-07](development/assignments/SL-07.md)
 Clean helper startup dependency STILL PRESENT R direct preview exited −1073741515, guest where VCRUNTIME140.dll returned 1. Same binary beside a signed Microsoft runtime in an isolated read-only folder opened and exited 0. Full MSI startup U. 
## D-19 · P0 critical · DISCOVERED · [SL-07](development/assignments/SL-07.md)
 Uninstall storage ownership STILL PRESENT S product.wxs custom storage, S/authority.rs:1563 and S/settings.rs:789–806 recursive cleanup remain. Actual sequencing and unrelated-file loss U. 
## D-20 · P0 critical · UNDER REVIEW · [SL-01](development/assignments/SL-01.md)
 Sample app list, pause orchestration, setup warning STILL PRESENT B [picker](audits/R2/evidence/bridge-pause.png), S A/ipc/bridge.ts:377 and C/controller.rs ListRunningApps. No new orchestration. Pause/resume U. 
## D-21 · P1 major · DISCOVERED · [SL-12](development/assignments/SL-12.md)
 Default-only export, overwrite and silent failure STILL PRESENT N/lib.rs export_diagnostics still constructs initial config with empty logs. B zero export status on failure. SL-12. 
## D-22 · P1 major · DISCOVERED · [SL-07](development/assignments/SL-07.md)
 Publishing and documentation drift STILL PRESENT S README, docs/RELEASING.md, docs/USER_GUIDE.md unchanged. Stable instructions still differ from packaging workflow. 
## D-23 · P1 major · ASSIGNED · [B-02](development/assignments/B-02.md)
 Form length and navigation REGRESSED B [full settings](audits/R2/evidence/bridge-all.png) 800 × 600 height 5,098 px vs 4,638, +460. Lock y=653 at 720 wide, y=711 at 400. More personalization increases scroll burden. 
## D-24 · P1 major · ASSIGNED · [B-02](development/assignments/B-02.md)
 Save affordances, scattered feedback and inline setup STILL PRESENT B [Home](audits/R2/evidence/bridge-home.png), [narrow](audits/R2/evidence/bridge-narrow.png), [dark](audits/R2/evidence/bridge-dark.png). Same anchors, shared form and submission points. 
## D-25 · P1 major · ASSIGNED · [B-01](development/assignments/B-01.md)
 Full accessibility and scaling UNVERIFIED Browser scans cannot verify sequential keyboard use, Narrator, nonactivating lock surface, mixed DPI or forced colors. 
## D-26 · P0 critical · DISCOVERED · [SL-05](development/assignments/SL-05.md)
 Cancellation of unrelated credential UI and consistent teardown STILL PRESENT S S/windows.rs:1797–1900 unchanged, S/authority.rs method-specific completion paths persist. No actual incident verified. 
## D-27 · P0 critical · DISCOVERED · [SL-08](development/assignments/SL-08.md)
 Performance, watchdog cost, recovery, capture and physical input qualification UNVERIFIED No new integrated benchmark or physical test. R1 working sets are historical. No commercial certification. 
## D-28 · P0 critical · UNDER REVIEW · [SL-01](development/assignments/SL-01.md)
1. **P0 · Delayed display of a synthetic secret.** B [evidence](audits/R2/evidence/synthetic-delay.png) and observations lateDisplay=1. A value already visible disappeared on lock (1 → 0). A response arriving after the state change rendered the fixture while locked. A/App.svelte:177–218 checks existing text on subscription but does not revalidate pending completion. The value is inside a live status region at line 630. Actual exposure to an observer, screen reader or capture product is unverified. SL-01 must invalidate outstanding displays and prevent secret announcements. No actual PIN was requested.
## D-29 · P0 critical · DISCOVERED · [SL-03](development/assignments/SL-03.md)
2. **P0 · PIN recoverability and consistency.** S S/secrets.rs:51–116 and authority.rs:1322–1370. A DPAPI-protected copy is an additional sensitive asset. Save and removal errors for that copy can be ignored. An old or missing copy after rotation is a risk. Validate atomic lifecycle and purpose-specific consent. Prefer verified reset over ongoing disclosure if approved. Do not discard existing credentials or alter recovery without a migration decision.
## D-30 · P0 critical · DISCOVERED · [SL-06](development/assignments/SL-06.md)
3. **P0 · Legibility under customization.** B the preview request accepted white background, white text and 30% opacity. S C/config.rs checks syntax and range independently. Equal foreground and background produce 1 to 1 contrast. Protect credential prompts independently and preview composited contrast. Preserve cosmetic freedom for noncritical text. H/overlay.rs:645–681 hardcodes English calendar strings. UI example date is fixed. Label sample time and localize native date.
## D-31 · P1 major · UNDER REVIEW · [SL-01](development/assignments/SL-01.md)
4. **P1 · Preference state ambiguity.** B get_autostart failure displays Off, startup and Lock remained actionable in all 96 cases. S N/owner.rs:1931–2055 ignores approval-write results, migration can encounter both scopes. Startup is a local setting. Explain its independence, verify actual persisted state, avoid claiming the shortcut is always ready. No registry change tested.
## D-32 · P1 major · UNDER REVIEW · [SL-01](development/assignments/SL-01.md)
5. **P1 · Coverage gap.** The only smoke change in the release delta checks wording. Add explicit tests for new preference conflicts, reveal lifecycle, preview parity and dark/high-contrast controls. Carry release tests onto the integration branch.

## D-33 · P1 major · VERIFIED · B-01
2026-12-12, isolated R4 46940f3. Run core name_guard. review/index.html literal failed resource rule. Corrected via 7f1778b, verified T4 on ac03ce6. See development/reviews/B-01-02.md.
## D-34 · P1 major · VERIFIED · B-02
2026-12-12, R4 7f1778b. Choose Ready, compare Home to Readiness. Hardcoded unavailable rows contradicted start eligibility. 9509490 separates availability from active coverage. Row values made addressable in 4de106f. Verified T5 in simulation. See development/reviews/B-02-03.md.
## D-35 · P1 major · VERIFIED · B-02
2026-12-13, R4 9509490. Select Conflict from clean Ready. Workspace.svelte dirty guard alone permitted Setup and Start. 4de106f blocks both pending resolution. Verified clean and dirty journeys in T5. See development/reviews/B-02-03.md.
## D-36 · P0 major · UNDER REVIEW · SL-01
2026-12-13, R4 native 33aebad source review. Queue a second status request during an in-flight metadata read after changing session. owner.rs single pending bit drops the newer trigger and sequence guard correctly rejects older result. May leave unknown until manual retry. Expect one coalesced fresh read, stale result ignored. Require deterministic test and Windows reconnect proof. No real-world incident asserted. 08bd758 regression passed in T6. See SL-01 review 2.

## D-37 · P1 major · VERIFIED · B-02
13 Dec 2026 review at 4de106f. 360 px Lock screen split unlabeled background and text inputs across rows. Workspace.svelte now uses grouped visible labels. 5a5f609 verified via journeys.mjs and [review](development/reviews/B-02-04.md).
## D-38 · P0 qualification · BLOCKED · SL-01
13 Dec 2026 T6 at 3d8d3cb and v0.1.11. Run owner_file_tests on restricted Windows. mklink lacks fixture privilege. Expect actual test of symlink rejection. Neither run reached that assertion. Requires disposable runner. No code fix claimed.
## D-39 · P1 major · CONFIRMED · SL-01 test isolation
13 Dec 2026 ac03ce6 cargo test --locked -j1 -p softlock-app --lib. a_plain_config_file_is_read expected schema text and received None once. Serial fresh run passed. Inspect shared WALK_PAUSE and test fixture isolation in owner.rs. Root cause and release reproduction unknown. R5-T3 confirmed 4/10 parallel and 0/10 serial failures. No fix yet.


