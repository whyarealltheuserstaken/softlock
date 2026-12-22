> PQ020 · 22 Dec 2026. Owner permitted physical qualification only on the designated test machine. Independent unsigned package review PASS WITH CONCERNS. Read docs/testing/RC020/Preflight.md before continuing. Pre-install hold for recovery verification and administrator access. No physical cycle, reboot, merge or release. Earlier authorization statements superseded only for that test machine.

> 2026-12-22 14:14 PST · Packaging only completed. Unsigned 0.2.0 candidate 91239ab on draft #137 descends from #136. Both 6/6 hosted workflows successful at final attempt. RC020-01 restore drill failure retained after retry. See docs/testing/RC020/README.md for hashes, signing and future qualification. Active development closed. Physical hold and installation, merge and publication restrictions unchanged.

> 2026-12-22 · ACTIVE DEVELOPMENT CLOSED · RELEASE HOLD · Draft #136 to main. Frozen source 30a1499, Neon RC-VERIFY PASS WITH CONCERNS for hosted CI only. No active implementation. Physical qualification blocked by owner. No install, merge, tag or publication. Read docs/RELEASE_HOLD.md from repository root first. Earlier status and assignments are historical.

> Closure update 16:28 PST · #135 30a1499 all six hosted workflows passed. D-38 hosted fixture passed, D-47 hosted 41–103 ms, D-61 hosted journal passed. See docs/testing/Closure/README.md. RC-VERIFY and physical qualification remain open. No installation approval.

> Release closure · 21 Dec 2026. Draft #135 codex/closure-rehearsal 30a1499f7907cf407a3cfda0253cfc26876d97bf. Local unsigned rehearsal MSI verified. No acceptance, personal installation, main or publication. Owner directs hosted CI only. Physical tests blocked. 130/132/133 accepted with concerns. 134 D-14 first migration required changes, implemented at 9adc6b6 awaiting independent review. D-56/57 author tests green. D-39/60 retested. D-38/47/61 require qualification disposition. Earlier entries historical. [Review](reviews/Closure.md) · [Log and next action](logs/Closure.md)

> R11-C2 · 21 Dec 2026 · Freeze. 130 accepted with concerns. 134 D-14 confirmed, D-60 verified, D-61 journal blocked. 132 D-56 and 133 D-57 require changes. D-39 UI fixture failure. No combined SHA, MSI, personal use or release. Earlier summaries historical. [Neon](assignments/R11-C3.md) · [Review and log](logs/R11-C2-review.md)

> R11-C1 · 16 December 2026 · Freeze. #130 201f8ca PASS WITH CONCERNS D-59 development only. #132 4207dbe D-56, #133 286b8f4 D-57, #134 06aca17 D-14 and new D-60 REQUIRED CHANGES. D-38 candidate pass, D-47 open. No combined build, personal or public approval. Prior gates remain. [Neon](assignments/R11-C2.md) · [Review and log](logs/R11-C1-review.md)

> R11 · 16 Dec 2026 · Feature freeze. #130 d30303c D-59 partial, #132 7031066 D-56 reopened, #133 886c31f D-57 reopened. All REQUIRED CHANGES. D-55 verified, D-58 loaded draft verified. D-14 reproduced and bounded storage approved. Neon assigned R11-C1. No combined SHA, MSI, personal use or release. Older summaries historical. [Assignment](assignments/R11.md) · [Log and reviews](logs/R11-01.md)

# R10 superseding dispositions · 14 December 2026
[Evidence](../testing/R10/README.md) · [Assignments](assignments/R10.md) · [Qualification](../testing/R10/ALPHA.md). D-55–59 recorded by independent review today, open with no verified fix.
- [#130](reviews/PR130-06.md) 276a7c8. D-51 VERIFIED mock. D-54 compensation VERIFIED controlled registrar only. D-55 CI blocker CONFIRMED unused config_revision. D-59 P0 DISCOVERED potential session notification loss on hotkey swap and unsupported registration success. Native test required.
- [#132](reviews/PR132-04.md) eb9b961. D-1/53 delayed action and conflicting duplicates pass. D-56 P0 CONFIRMED mock epoch retirement before validation, stale untagged acceptance. Native lifetime qualification pending.
- [#133](reviews/PR133-01.md) 053cdba. D-57 P0 CONFIRMED five transitions show Ready. D-58 P0 CONFIRMED draft visibility and shortcut presented as effective. UI head lacks #132. Draft preservation and sampled accessibility pass.
- D-14 durable config, D-38 symlink fixture and D-47 timing remain open. Current branch MSI checks green including Windows 2025. No combined proof. Earlier dispositions otherwise retained.
# R9 superseding dispositions · 13 December 2026
[Tests](../testing/R9/README.md) · [#130](reviews/PR130-05.md) · [#132](reviews/PR132-03.md) · [Corrections](assignments/R9.md)
- D-50 failure mapping verified by source, actual task panic not induced. D-51 partial. Late telemetry event passes. External offer leaves stale checkbox and concurrent update check swallows successful preference receipt. D-54 partial. Exact ordinary compensation conflict passes. Old registration claim fails under double refusal. Watcher and offer still use old helper. C5 assigned at 4c6e823.
- D-1 and D-53 partial at a5196b9. Delayed startup and ordered reconnect pass. Late unsequenced action, contradictory duplicate and publisher lifetime gates remain. B-03B.3 assigned.
- D-14 durable persistence open. D-38 privilege blocked. D-47 timing unqualified. MSI Windows 2025 cancelled. D-13 ordinary orders, D-39 through D-49 prior verified scopes and D-52 retained. Other dispositions unchanged.
# R8 superseding rows · 13 December 2026
[Independent evidence](../testing/R8/README.md) · [#130](reviews/PR130-04.md) · [#132](reviews/PR132-02.md) · [Neon](assignments/R8.md)
- D-13 two ordinary orders verified. D-50 competing write corrected, public error edge cases remain. D-51 direct reply corrected, delayed event REOPENED. D-52 VERIFIED formatting. Engineering 456c745.
- D-54 P0 DISCOVERED by source review at 456c745. owner.rs registration failure can replay old document with later revision. C4 must test compensation and uncertain readback. Unverified physically.
- D-1 and D-53 partial at eb12b5b. Cold start passes WebView2. Stale read restores on and old identity. Controls insufficiently gated. D-48/49 frontend passes.
- D-14 durable storage open. D-38 fixture blocked. D-47 timing remains open with unchanged threshold. Prior rows otherwise retained.
# R7 current overrides · 13 Dec 2026
[Evidence and reproduction](../testing/R7/README.md) · [Engineering](reviews/PR130-03.md) · [UI](reviews/PR132-01.md) · [Neon](assignments/R7.md). New items CONFIRMED and assigned, no verified fix yet.
- D-13 partial. Normal paired operations pass both orders. D-50/51 block closure. D-14 remains open. D-8 and D-39–42 prior scopes retained. D-38 privilege and D-47 timing still pending.
- D-50 P0 #130 60aed8c owner.rs. Public preference errors discarded and competing writer before readback can yield success with lost edit. C3.
- D-51 P0 same candidate bridge.ts. External reply off while visible preference stays on. C3.
- D-52 CI blocker same candidate owner.rs test formatting, three OS jobs. C3.
- D-48 tested blocking alert and D-49 responsive transfer verified frontend only at #132 27c8eb6. D-43–46 prior scope retained.
- D-1 family P0 #132 production adapter offline misstates protection. B-03B.1. D-53 P1 same candidate About metadata placeholder 0.1.0. B-03B.1.
- Remaining rows as previously recorded. Historical rounds follow.
# C1 superseding dispositions · [evidence](../testing/R6-C1/README.md) · [130](reviews/PR130-02.md) · [131](reviews/PR131-02.md) · [Next](assignments/B-03B.md)
- D-8, D-40, D-41, D-42 VERIFIED at mock scope on 6514c31. Draft retention, rejection isolation and pending guards pass. Native cancellation and session changes unqualified.
- D-13 REOPENED P0. Preference off displayed, authority returns on after full save. SL-02 C2. D-14 remains blocked.
- D-39 VERIFIED test scope 40/40 again. D-38 fixture blocked. D-47 qualification open after prior 571 ms. Keep strict 500 ms gate.
- D-43 focus, D-44 unknown-state announcement count, D-45 preview data and D-46 adaptive rail VERIFIED component scope at 91663cd. WebView2, Narrator and actual mount pending.
- D-48 P1 CONFIRMED 13 Dec 2026 on 91663cd. Error repeats the same label in live Status and alert Banner. Require one live owner before Home binding. Speech unverified.
- D-49 P1 CONFIRMED same date and SHA. AppShell hides focused rail at compact width, focus falls to BODY. Require visible Menu focus before mount acceptance. Both assigned B-03B, no fix yet. [Reproduction](../testing/R6-C1/c1announce.mjs).
- Remaining rows unchanged. Original round follows.
# R6 · Current defect matrix
13 Dec 2026 · [R5 details](R5-MATRIX.md) retained. This matrix governs candidate status. D-1 through D-39 keep their prior reproduction records. New rows below are the persistent records for D-40 through D-47, discovered 13 Dec 2026. [Tests E1–5 and U1–2](../testing/R6/README.md) include commits, procedure and observed failures. New open items have no verified fix or PR beyond the listed candidate.

|IDs|Disposition and next proof|
|---|---|
|1,2,4,7,20,28,31,32,36|SL-01 partial. Status and reveal E2 pass in mock. Native tray, consent, foreground, session churn, registry and capability proof still open.|
|3,10,12|Released label and default preview, old marker work superseded.|
|5,6,18,19,22|SL-07 open. Startup, MSI prerequisites, unrelated files and release guidance need disposable client proof.|
|8|Original two failures verified corrected in E2 only. SL-01B remains open for D-40–42, cancellation and real correlated test outcome.|
|9,15,26,29|SL-03/04/05 unresolved. Authorization scope, viable methods, credential consistency, teardown and recovery require authority and hardware evidence.|
|11,30|SL-06 open. Contrast, native parity and display coverage.|
|13|Ordered example passes E2. REOPENED for E3 cross-operation overwrite. SL-02 incomplete.|
|14|SL-02 blocked on durable effective revision, storage approval and interrupted-write/conflict proof. No service changes in 130.|
|16,17,27|SL-05/08 unqualified platform effects, restoration, performance, capture and physical behavior.|
|21|SL-12 export privacy and reliability still open.|
|23,24,25|B-03 partial, no production mount. Test draft preservation, focus and scaling in actual app.|
|33,34,35,37|Prior isolated fixes retained. U1 available. No production parity claim.|
|38|BLOCKED fixture privilege on both base and candidate. Run full suite on disposable symlink-capable runner.|
|39|VERIFIED E1 test scope at 85e2417, 40/40. No release claim.|
|40|P0 CONFIRMED E3 both builds. Global save flag resets newer draft. SL-01B App.svelte request and draft correlation.|
|41|P0 CONFIRMED E4 at 85e2417. Refused values enter effective view. SL-02 bridge.ts isolate rejection from applied state.|
|42|P0 CONFIRMED E4 at 85e2417. Wizard Back and replacement PIN input during pending operations. SL-01B invalidate obsolete intent.|
|43|P1 CONFIRMED U2 at e94bbcb. Compact focus stolen by Prompt close. B-03A restore heading on navigation.|
|44|P1 CONFIRMED U2. HomeView duplicate guidance and multiple live regions. Consolidate, then test narration.|
|45|P1 CONFIRMED U1 and source. Hardcoded clock/date in SettingsLayout. Inject localized preview data.|
|46|P1 CONFIRMED U2. Fixed-width AppShell rail splits words. Adaptive compact mode required.|
|47|P0 BLOCKED E5 at 85e2417. Arming exceeded CI threshold. Investigate matched runner timing, no root cause yet.|

[130 corrections](reviews/PR130-01.md) · [131 corrections](reviews/PR131-01.md) · [Neon](assignments/R6-Neon.md)
