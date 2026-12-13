# R5 · Defect disposition · 2026-12-13
[Original observations](../KNOWN_ISSUES.md) · [R5 reruns](../testing/R5.md) · [packets](INDEX.md). Compare v0.1.11 to engineering 3d8d3cb and isolated UI 5a5f609. They are separate. Production on integration remains v0.1.11. Open means no verified correction. Partial means selected tests or source changes exist, without full acceptance. R2 evidence is retained where code is unchanged. A test gap alone is not evidence of failure.

|D-ID|Finding and current evidence|Disposition · owner task and remaining proof|
|---|---|---|
|1|Unknown and transitions now distinguished in T2/R5|Partial · SL-01 real disconnected boot and menu|
|2|Tray mapping changed, Home alternative only staged|Partial · SL-01/B-03 verify availability and labels together|
|3|Default OS Lock shipped and asserted|Released label only · guide tracked in 22|
|4|Response timestamp and full projection replace partial events|Partial · SL-01 live fallback notice, tooltip and reconnect|
|5|Sign-in flash neither proved nor excluded|Unverified · SL-07 capture cold sign-in|
|6|Tray preference shipped, coexistence uncertain|Partial · SL-07 dual scopes, upgrade and repair|
|7|Unknown Hello and acknowledgement defaults improved|Partial · SL-04 verify real service consent across all entry points|
|8|Fake-only test completion guard. Rejected Finish still closes and PIN error says saved in R5|UNDER REVIEW · SL-01B candidate `5a3ebc8` (PR #130), `outcomes.mjs` green, awaiting independent review|
|9|Method offers, bounds and cooldown unchanged at authority|Open · SL-04 all subsets and enrollment loss|
|10|Native opaque preview and default typography corrected in release guest|Released · retain preview comparison|
|11|Live HUD exists, preview parity unproved|Partial · SL-06 composited mode/DPI matrix|
|12|Production marker already separated|Superseded · preserve capture probes|
|13|Disabled auto-check submitted true after clock change in R5|UNDER REVIEW · SL-02 adapter candidate `85e2417` (PR #130), `outcomes.mjs` & `outcomes.spec.ts` green, awaiting independent review|
|14|Effective revision and durable writes missing|Open · SL-02 race two writers and interrupt persistence|
|15|Confirmation scope remains release concern|Open · SL-03 reject stale or mismatched approval using synthetic tests|
|16|Awake, lid and battery restoration claims|Open · SL-05 verify AC/DC journal, SL-08 heat and network effects|
|17|Hardening, takeover and sensors unqualified|Unverified · SL-08 effect ledger and unsupported-device behavior|
|18|Guest standalone helper prerequisite failed in R2|Open · SL-07 clean MSI matrix, no assumption of MSI failure|
|19|Storage ownership concern in cleanup|Unverified · SL-07 unrelated sentinel survives repair/removal|
|20|Samples absent in observed DOM, no orchestration proof|Partial · SL-01/08 verify real discovery, pause and resume|
|21|Diagnostics content and error reporting|Open · SL-12 validate allowlist, failure and collision|
|22|Publishing and guidance drift|Open · SL-07/08 compare build IDs, guide and actual actions|
|23|Long single form still shipped|Partial · B-03A primitives/shell/views candidate `9b0d921` UNDER REVIEW; production mount gated on SL-01B handoff|
|24|Draft affordance and feedback staged|Partial · B-03/02 test real conflict and unsaved navigation|
|25|Browser checks pass in isolation|Unverified native · B-03 physical focus, Narrator and scaling|
|26|Prompt cancellation and teardown across methods|Open · SL-03/05 separate owned prompts and restore failure cases|
|27|Resource, watchdog, capture and physical evidence|Blocked · SL-05/06/08 lab metrics and owner W1–W4|
|28|Stale synthetic reveal absent under controlled IPC|Partial · SL-01 real foreground, hide, expiry, session switch and Narrator|
|29|Recoverable credential consistency unchanged|Open · SL-03 validate atomic outcomes. No migration or disclosure policy change|
|30|Unconstrained cosmetic contrast on native host|Open · SL-06 adversarial colors, 4.5 to 1 essential text|
|31|Startup failure no longer writable in mock|Partial · SL-01/07 native readback after denied write|
|32|Added adapter and journey tests|Partial · SL-01/06/07 native parity, setup and installer tests remain|
|33|Review name literal corrected|Verified isolated · B-01 T4 name guard|
|34|Preflight now distinct from active status|Verified isolated · B-02 readiness assertions|
|35|Clean conflict blocks Start and Setup|Verified isolated · B-02 clean and dirty cases|
|36|Queued refresh retains latest sequence|Partial · SL-01 R5 unit pass, real rapid reconnect pending|
|37|Compact swatches and date options grouped|Verified isolated · B-02 labeled controls at 320/360/510|
|38|Symlink fixture lacks permission on release and candidate|Blocked · SL-01 disposable supported runner before signoff|
|39|Plain file test failed 4/10 pairs parallel, 0/10 serial|UNDER REVIEW · SL-01 candidate `0e2d1de` (PR #130), 0/20 serial & 0/20 parallel failures, awaiting independent review|
