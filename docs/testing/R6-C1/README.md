# Independent C1 evidence · Windows x64 · 13 Dec 2026 · Codex
Repeat [R6 procedures](../R6/README.md) in clean disposable clones. Use Edge 159, ports 41927 and 5194 separately. No installed service, physical inputs or credentials exercised.

## 6514c31db48099a7f0a214b520b665de82336566
- E1 two named tests, 20 serial and 20 parallel runs, 40/40 passed. Full serial app library 25/26, D-38 fixture privilege failure. Retain symlink assertions and rerun on capable Windows host.
- E2 npm run check and build passed with two existing Wizard warnings. Playwright with qa.config.ts 33/33 passed. outcomes.mjs all three false. status.mjs 96 rows, zero bad, 20 reconnects, delayed reveal zero, ordinary visible 1 then 0.
- E3–4 race.mjs preserved newer edits and off in display and following save. rejection.mjs initial true, rejected false, reopened wizard true. lifecycle.mjs Back and replacement PIN editing disabled while pending. A true closedAfterBack reflects completion without Back being accepted.
- Copy c1receipts.mjs and c1order.mjs to app root and run like E2. After a previous success, simulated cancelled or rejected non-applied replies, transport failure, session change and obsolete success after newer rejection each gave shown=false and retained=true. Native cancellation untested. Both submission orders yielded the following results with mock IPC.

Last writer | Checkbox | Modeled effective | Next full payload
---|---|---|---
Preference | off | off | off
Full save | off | **on** | off

- Copy c1_order.rs into crates/softlock-service/tests in a scratch checkout. Run cargo test --locked -j1 -p softlock-service --test c1_order -- --nocapture. Uses real Authority with test ServicePlatform. Models the owner request sequence, bypasses Tauri and disk. Both Applied in each ordering. Full then preference GetConfig reads true → false. Preference then full reads false → true. Expected final false in both. FAILED preference lost. This negative control exercises stale document plus fresh revision. It cannot verify a future writer fix by itself.

## 91663cdeab9a27c2793e175c6e1764c0ebc73546
U1 check/build passed with same warnings. review.test.mjs and b03a.test.mjs passed including keyboard, fixture boundary, localized and absent preview, axe and adaptive navigation cases. U2 original focus probe now reached H1 About and wide H1 Home, then timed out targeting a now-hidden rail. Repeat U2 with c1focus.mjs opening compact menu at 720px. One unknown status, one guidance block, no sampled overflow. Review fixtures only. [Light](unknown.png) · [Dark](home-dark-320.png) · [Forced colors doubled text](forced-720-200pct.png).

## D-47
Earlier 85e2417 Windows 2022 job 151175161248 printed 40–571 ms, median 41. On [130](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49149094843) 36 checks green. Jobs 151191635403 and 151191635357 printed 41–42 and 40–42 ms respectively. Log lines can repeat. service_session.rs retains strict <500 ms. No attribution to runner or production. Preserve failed trace, compare matched repeat runs with worker load and launch timestamps, investigate outliers before qualification.

## Additional Edge observations
Run node c1announce.mjs in the UI review directory as for U2. Loading, unknown, conflict and ready each exposed one status. Error exposed role=status Action failed plus role=alert Action failed with guidance. DOM duplication confirmed, speech not measured. About BUTTON at 1050×730 became BODY at 360×730 after 250 ms. Repeated twice. See D-48/49.

11:10 PST · [131](https://github.com/whyarealltheuserstaken/softlock/actions/runs/49149552119) 20 checks green including ci ok 151199062958. Windows 2022 job 151193093566 printed 41 ms, 2025 job 151193093440 printed 41–42 ms. #130 ci ok 151197677231. These results apply to the reviewed checks, not the upcoming mounted build. GitHub mergeability was true at intake and recalculating on #131 after documentation publication. Verify current base and recompute before any PR action.
