> 2026-12-22 · ACTIVE DEVELOPMENT CLOSED · RELEASE HOLD · Draft #136 to main. Frozen source 30a1499, Neon RC-VERIFY PASS WITH CONCERNS for hosted CI only. No active implementation. Physical qualification blocked by owner. No install, merge, tag or publication. Read docs/RELEASE_HOLD.md from repository root first. Earlier status and assignments are historical.

# Decisions · 2026-12-12
D1 Approved by owner. Main lacks two release commits. Use pinned release descendant instead of squash or cherry-pick to preserve feature and security history. Requires separate integration branch. Recheck on ref movement. See development/INDEX.md.
D2 Approved direction. Prefer paired physical/software view and Windows controls over dashboard and macOS imitation. Keeps essential state prominent, costs preview space on narrow layouts. Semantic text, focus, opaque credential region and conservative guards mandatory. Styling is revisitable after usability feedback. See audits/R3/Design.md and B-01.
D3 Approved bounded separation. Develop UI in isolation instead of wiring unstable DTOs. Costs fixture maintenance but avoids production claims and keeps current behavior. Revisit after verified slice contracts. See SL-01 and B-02.
D4 Pending owner review. Retain verified View PIN and existing credential storage versus reset-only migration. No change until authorized. Also hold durable storage migration, policy changes, mandatory rehearsal, prerequisite distribution, signing, new service evidence protocol and physical lab changes for review. See SL-02 through SL-08.

D5 · 2026-12-13 · owner assigned Neon implementation and Codex independent review. Use two current parent branches. A single stale combined branch would lose D-36 and D-37. Require ancestry and parity before future integration. Cross-branch logs cost coordination but keep unqualified changes out of the production path. Revisit after SL-01 review.

D6 · 2026-12-13 · owner authorized incremental UI work. Start shared controls, navigation and static views now rather than waiting on all engineering. Isolate unverified stateful views. Preserves native behavior and limits accidental simulated claims. Revisit per component contract in B-03. D4 holds for migrations, policy, installer and new evidence protocol remain.

D7 · 13 Dec 2026 · Codex independent reviewer. Both R6 submissions need corrections. Retain separate heads rather than integrating on passing happy-path tests. The structural merge tree is clean but stale responses and accessibility failures block acceptance. Production mounting is next after component-specific gates. Revisit on corrected immutable heads. No owner policy or installation change.

## R6-C1-01 · 2026-12-13 · bounded development integration approved
Accept #131 component ancestry on codex/r6-b03b with the integration records. Keep #130 separate until authoritative readback passes. Waiting on unrelated native qualification would delay navigation unnecessarily. Combining both now would carry a known preference overwrite. Cost is a later coordinated App.svelte merge. No policy, storage or release authority granted. Revisit after [C2](development/assignments/B-03B.md) and native review.

## R7-01 · 13 Dec 2026 · scoped visual evaluation
Allow offline compiled UI and disposable guest-only visual trial of #132. Reject direct host launch because native startup manages tray startup, file watchers and hotkeys. Both candidates require corrections before integration. UI-only review minimizes delay but lacks trustworthy status and metadata. Revisit after [C3 and B-03B.1](development/assignments/R7.md). No installer, authentication or release approval.

## R8-01 · 13 Dec 2026 · withhold combined integration
Both heads green, independent stale-event and initial-read probes fail. Retain both histories separately until [R8 corrections](development/assignments/R8.md) pass. Avoid shipping a misleading status. Allow immediate service-free visual evaluation in the local QA WebView2 host with original dist. Trade-off is no Tauri backend coverage. No product dependency or security policy change.

## R9-01 · 13 Dec 2026 · page implementation approved separately
Hold combined acceptance for reproduced receipt, registration and stale protection defects. Avoid coupling visual progress to the Windows installer or storage track. Authorize [production B-03C](development/assignments/B-03C.md) on the UI lineage with serial App.svelte ownership and independent gates. No change to authentication, system policy or release authorization. Reconsider combined merge after [corrections](development/assignments/R9.md).

## R10-01 · 14 Dec 2026 · personal use withheld
Prefer separate service-free #133 visual evaluation until [R10 gates](testing/R10/ALPHA.md) pass. Combined merge and installer blocked by source defects and failed CI. A passing individual MSI job cannot qualify a merged client. Permit preparation of isolated lab fixtures and tests now. Revisit on exact corrected heads and physical evidence. No main changes or release.

D-R11 · 2026-12-16 · Owner approved D-14 only under D4. Select service-controlled atomic non-secret settings and revision over volatile state to prevent acknowledged edits disappearing after restart. Preserve original file, permissions and rollback. No credential migration. Revisit if compatibility requires broader changes. [Implementation gate](development/assignments/R11.md).
R11-C1 · 16 Dec 2026 · Reviewer retains D-14 scope but rejects independent JSON and TOML replacements without a recovery protocol. A failed second replacement permitted stale writes after restart. Reconsider on passing boundary11 and crash evidence. See testing/R11-C1.
R11-C2 · 21 Dec 2026 · Preserve feature freeze and 130 acceptance. Withhold integration due to reproduced multiple-writer and stale-session failures. Reassess after R11-C3 evidence. No expansion of storage or policy approval.
21 Dec 2026 · RC1. Owner permits hosted CI only and defers physical qualification. Preserve frozen rehearsal SHA and full ancestry. No assumption of personal-use safety. Require independent review of coordinator changes before promotion. See development/reviews/Closure.md.
