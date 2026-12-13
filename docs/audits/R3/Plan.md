# SoftLock R3 · Review and delivery register
12 December 2026 · Planning only · [Baseline](Baseline.md) · [Study](Prototype.html) · [Comparison](Compare.html) · [Design](Design.md) · [Flows](Flows.md) · [Contracts](Contracts.md)

**Recommendation** · Make the app a dependable way to leave a live Windows desktop running for trusted software. Lead with whether it is safe to step away, explain physical visibility and software access side by side, and show how to return. Keep specialist evidence one level deeper. SoftLock leaves a signed-in session available to software. It cannot supply Windows session isolation or protection from malicious software, theft or forced restart. Recommend native Windows lock for stronger separation and disclose possible automation interruption. No commercial qualification yet.

Try First launch → finish → Start SoftLock → View lock screen → simulated return. Then try Service unavailable, Check again and No response. In Ready, edit Lock screen and preview. Try Save conflict and compare incoming values. Use theme and width controls. No real credentials, device changes or network integration.

## Assignment ledger
All items proposed and unissued. M 3–5, L 6–10 engineer days. XL needs several separately reviewed 1–2 week slices. Lab scheduling excluded. P0 blocks release. P1 design can proceed immediately in isolation after assignment approval. Each link contains its own test and report requirements.

|Priority|Packet|Delivery|Prerequisites and size|
|---|---|---|---|
|P0|[SL-01](../../development/assignments/SL-01.md)|Truthful status, stale responses, PIN lifecycle and production fixtures|Approved release ancestry · L|
|P0|[SL-01B](../../development/assignments/SL-01B.md)|Correct action outcomes|SL-01 · M|
|P0|[SL-02](../../development/assignments/SL-02.md)|Persist effective settings|Storage decision · L|
|P0|[SL-03](../../development/assignments/SL-03.md)|Bind sensitive approval|02 and owner PIN policy · L|
|P0|[SL-04](../../development/assignments/SL-04.md)|Align return routes and setup|01B, 02, 03 and recovery policy · XL|
|P0|[SL-05](../../development/assignments/SL-05.md)|Verify restoration through failure|Journal decision · L|
|P0|[SL-06](../../development/assignments/SL-06.md)|Keep native prompts readable|Capture harness · L|
|P0|[SL-07](../../development/assignments/SL-07.md)|Qualify installation and startup|Packaging decision · L|
|P0|[SL-08](../../development/assignments/SL-08.md)|Prove claimed capabilities|01, 05, 07 · L|
|P1|[SL-12](../../development/assignments/SL-12.md)|Make diagnostics useful and private|02 and 08 · M|
|P1|[B-01](../../development/assignments/B-01.md)|Isolated visual foundations|Design review · M|
|P1|[B-02](../../development/assignments/B-02.md)|Rehearse complete journeys|B-01 and draft contract · L|
|P1|[B-03](../../development/assignments/B-03.md)|Integrate approved views in slices|B-02 and all A gates · XL|

## Sequence and file ownership
- **M0 verified** · release pinned and distribution compared. Integration approval outstanding. No fix accepted. R2 regression evidence [retained here](Evidence/R2-observations.json).
- **M1 parallel** · SL-01 sole owner of app, bridge and native owner. SL-02 drafts persistence tests and schema in isolation. SL-05 owns platform journal tests, SL-06 overlay and host tests, SL-07 packaging and manifest only. B-01 has a separate review tree. No shared generated files or lockfile churn.
- **M2** · SL-01B takes app after 01, then 02 lands adapter. One service integrator serializes authority.rs, controller.rs and windows.rs changes in order 02 → 03 → 04 → 05 → 07 runtime → 08. SL-06 hands session.rs to 04 after renderer proof. SL-05 hands settings.rs to 07. Tests and independent platform modules can proceed earlier. SL-12 follows 08. New cross-boundary changes require recorded schema approval and rerun of consumer tests. B-02 starts against versioned review fixtures only. No dual editing App.svelte.
- **M3** · Freeze only after Contracts.md proof and owner decisions. B-03 subsumes R2 09 shell, 10 onboarding and 11 daily actions. Keep review harness out of release. Compare each slice against tagged behavior before advancing. No accidental delivery of unrelated branch changes.
- **M4** · Independent qualification. Reviewer inspects parent, raw diff, tests, actual artifacts and recorded environment, recreates failures and reruns acceptance. Record ID, tip, date, evidence, remaining defect, owner and next gate here. PASS closes. PASS WITH CONCERNS requires tracked nonblocking issue. REQUIRED CHANGES needs targeted resubmission. FAIL rejects the slice. BLOCKED records missing evidence. Security and recovery gaps cannot pass by waiver in this plan.

## Whole-product release gate
1. Clean supported Windows guest, upgrade from prior build, repair, rollback, unsupported prerequisite and custom install. Reconcile hashes for app, service, broker and host. All four installed files currently report NotSigned. Require explicit distribution trust decision before public release.
2. Zero false on/off frames or false completion in the state table, 20 reconnects, reordered receipts, Busy and loss during save, verification or restoration. Verify window, tray, wizard, shortcut, trigger and fallback parity. Zero fictional production data or exposed secrets in support artifacts.
3. Independently witness authorized real start, enforcement, all approved return methods, native fallback, restoration, power policy and recovery on disposable Windows equipment with an independent recovery operator. Test each supported monitor and input configuration, capture path and claimed agent version. Record physical and software observations separately. No claim for untested paths. No user-machine disruption.
4. Map every v0.1.11 control to a reachable equivalent. Pass keyboard-only, Narrator, forced colors, reduced motion, light/dark, 320 logical px through wide, 100–200% text and DPI, multi-monitor transitions and all SL-06 contrast probes. Zero unreachable actions or focus traps. Compare five cold launches, idle CPU and working set with identical baseline hardware. Investigate median regressions over 10% before approval.
5. Ten representative users split between newcomers and operators. At least nine correctly distinguish both lock choices and identify a recovery route without coaching. Zero users interpret an unknown state as safe to leave. Repeat after critical copy changes.
6. [Study results](Evidence/verification.json) and [harness](Evidence/R3final.cjs) cover 190 document-width checks, ten flow assertions and six automated axe scans in Edge. No reported overflow, script errors or axe violations in that sample. These checks do not establish real enforcement, native accessibility, individual clipping or usability. Comparison loaded all twelve images at 360 and 1280 px.

## Opportunity roadmap
No new navigation until each capability qualifies. Existing settings stay visible with truthful support labels. Costs are relative planning estimates.

|When and destination|Value and feasible first slice|Risk and proof before expansion|
|---|---|---|
|P0 Readiness · L|Verified checks using 01/08 evidence. Prevent unsafe departure.|Unsupported stays unknown. Prove freshness across sleep and display changes.|
|P0 Session · L|Restore existing power choices via 05. Protect long jobs.|Battery and system drift. Verify AC/DC restoration before optimization.|
|P1 Recovery · M|Offline rehearsal of return steps with no service mutation.|Separate practice from actual test. Zero credential capture or lock calls.|
|P2 Readiness · L|Agent compatibility rehearsal with synthetic content and explicit operator confirmation.|No desktop recording or privileged exception. Scope result to tested build, display and capture path.|
|P2 Session · L|Named profiles as reviewed diffs over effective settings. Reduce repeated setup.|No secrets or automatic grants. Every sensitive change repeats authorization. Requires 02–04.|
|P2 Recovery · M|Opt-in local summary of duration, outcome and restoration.|Retention and deletion controls. No titles, keystrokes, prompts or screen content.|
|P2 Session · M|Deadline reminder for long jobs. Begin with local notification.|Sleep, clock changes and missed deadlines. Never auto-unlock or stop work.|
|P3 Lock screen · XL|Per-monitor privacy for shared desks after topology proof.|Unknown screens use reviewed conservative coverage. Test hotplug before any differentiated visibility.|
|P3 Lock screen · L|Optional progress-only view with bounded local percentage.|Public data leakage. Reject free-form payloads. Stale progress disappears. Preserve return instructions.|
|P3 Session · XL|Authorized local automation status integration for schedulers.|Separate threat review, owner-bound least privilege, explicit revocation. No remote listener, hidden monitoring or unlock API.|

## Owner decisions
1. Approve the pinned ancestry-only integration path and separate SL-01 review. No merge or implementation is implied by this record.
2. Endorse the paired Home direction and four-group onboarding for usability testing. Preserve disclosures and explicit real test. Confirm whether real rehearsal is mandatory before first unattended use.
3. Decide the evidence required for full confirmation and whether to fund new service reporting if missing. Recommend qualified wording until demonstrated.
4. Approve durable configuration ownership, migration and rollback policy, consent versioning, method eligibility and existing-user recovery. Decide retained verified View PIN versus reset-only separately. Preserve current feature pending decision.
5. Approve journal behavior, prerequisite distribution and signing strategy, and a disposable physical/VM lab with recovery supervision. No live-machine tests.
6. Defer profile grants, summary retention, automation permissions and differentiated monitor policies to separate reviews. No future feature is included by default.

