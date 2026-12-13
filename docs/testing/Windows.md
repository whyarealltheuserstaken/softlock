> **R6 HOLD · Historical R5 identity only. No integrated R6 installer. Do not schedule this checklist until [build qualification](R6/BUILD.md) and a new pinned manifest.**

# R5 · Owner-only qualification
**No action now.** No approved binary exists for these tests. Do not use the installed release or the HTML/Svelte simulation. Target for W1–W4 is Windows x64 v0.1.11 development from **3d8d3cb6cb8040fd54e2d900c0d3c4c53c2b3d90** only. Before scheduling, engineering must attach a verified installer and SHA-256 manifest for app, broker, host and service. A newer candidate requires an updated record. Until then each row is BLOCKED. No normal-computer tests.

**Disposable physical Windows device required for all four.** A VM cannot qualify these observations. Engineering prepares a clean test account, working Hello and backup SoftLock PIN, authorized recovery operator, two monitors at different scales, synthetic document and authorized local automation. Use [recovery guidance](../RECOVERY.md), keep the machine attended and stop on missing coverage, unknown state or failed return. Never record credentials or private desktop content.

|ID · same pinned build|Procedure|Expected and evidence|
|---|---|---|
|W1 physical input and displays|Start once with opaque mode and the synthetic document focused. Observe both screens and try ordinary physical typing, click and pointer movement.|Each screen covered, prompt legible, no underlying edit or click. Note scales, visibility and yes/no input effects. Photo of synthetic overlay only if needed.|
|W2 actual tool compatibility|During W1 allow the authorized tool one predetermined harmless edit. Inspect document after W3.|Only the agent marker appears. No new permission, no unexpected capture. Record tool/version, capture method and observed outcome. No universal compatibility claim.|
|W3 trusted return|Cancel Hello, then complete it. Observe visible status and ordinary cursor/input on return.|Cancellation leaves protection intact. Authorized success restores control once. Record cancellation and return result without prompt imagery.|
|W4 alternate route and readability|Repeat once with the configured shortcut, alternate approved visibility mode and SoftLock PIN. Observe return prompt and post-return focus. If using Narrator confirm no unsolicited secret announcement.|No unintended gaps, accurate visibility, readable essential text, authorized return and normal input. Record monitor and assistive observations only.|

Return build manifest reference, Windows build, time and zone, W IDs and PASS/FAIL/BLOCKED with concise deviations. **Engineering owns disposable VM tests** for installer, startup, settings persistence, restoration readback, repeated cycles, unavailable service and failure handling. No owner repetition.
