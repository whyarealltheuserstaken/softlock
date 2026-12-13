# SoftLock R3 / Windows design system
[Prototype](Prototype.html) · [Visual comparison](Compare.html) · [Interaction map](Flows.md) · [Measured palette](Evidence/Contrast.md)

**One desktop, two views.** A person leaving an agent running must understand the difference between hiding the desktop from people at the desk and retaining software access. Put that difference in two aligned pictures of the same synthetic workspace. Use a concise, literal status above both. Never sample an actual desktop. An operator opening Recovery sees what is known, what needs verification and the next safe action.

## Review and design rationale
Critical · At 0.1.11, N/owner.rs:865–881 encodes missing state as Locked. A/App.svelte:331 surfaces that projection. This defeats the primary task. Show uncertainty explicitly and retain conservative guards. Critical · A/App.svelte:177–218,630 risks a stale reveal and a secret live announcement. Separate visible confidential content from general feedback. High · A/App.svelte:555–646 mixes locking, setup, diagnostics, credentials and startup in the first group. Move them to task owners. High · At 800 CSS px the R2 document reached 5,098 px. Give each route a heading and its own scrolling pane. Medium · Inline and native previews disagree at low opacity. Critical copy gets an independent opaque backing.

The first layout repeated service metadata, readiness badges and shortcut chips. Those details now live under Readiness and Shortcuts. Keep the paired views because they answer a question specific to SoftLock. Keep R2 A's stable navigation, B's short review and C's evidence on demand. Do not expose an activity dashboard by default.

## Apple HIG → Windows
Applied the installed apple-design plugin, its web-build, tokens and cross-platform references, and checked the headings below against the full local Apple HIG reference set in apple-design/references/hig. Page names refer to that snapshot. The numeric Windows tokens and layout thresholds below are product proposals. They are not Apple specifications.

|Local source and principle|Application to SoftLock|
|---|---|
|layout › Visual hierarchy · “Order content by relative importance.”|State and next action lead. Context precedes detailed settings. Replace the long anchor list with stable routes.|
|onboarding › Best practices · “Teach through interactivity.”|Use a non-locking rehearsal. Optional tips can wait. Required disclosure, recovery and verification stay explicit.|
|accessibility › Vision · “Convey information with more than color alone.”|State icon, words and action. Announce once with Windows Narrator through semantic elements. Never announce secret values.|
|typography › Ensuring legibility and Conveying hierarchy|Segoe UI Variable and scalable text. Keep labels at regular or semibold weight. Preserve system zoom, OS text size and line wrapping.|
|color › Best practices and dark-mode › Best practices|Semantic colors, Windows appearance and contrast themes. Override in the study toolbar for comparison only. Keep content opaque.|
|designing-for-macos › Best practices and sidebars › Best practices|Translate desktop familiarity into native Windows frame, right-click tray menu, labeled sidebar, compact drawer and Windows shortcuts. No traffic lights, Command keys, bottom tab bar or Apple assets.|
|buttons › Style and Content|A single emphasized verb per task. Windows sentence case. Default OS Lock retains the shipped name pending copy approval.|
|settings › General settings and Task-specific options|Startup belongs with shortcuts. Preview next to visibility. Disclosure for protections. No bulk-save ambiguity.|
|feedback › Best practices|Local validation and durable recovery guidance. Completion requires service evidence. Routine success stays inline.|
|focus-and-selection › Best practices and motion › Best practices|Native focus order, predictable restoration, no focus stealing during background refresh. No delay on security transitions.|

## Geometry and type
Regular width uses one fixed navigation rail with the content aligned to a common leading edge. Compact width replaces the rail with a labeled Menu while keeping state and primary action near the top.

```text
Regular  ≥900                            Compact  <720
┌ SoftLock ──────────────────────────┐   ┌ Menu   SoftLock ─────┐
│ Home     │ Home          State     │   │ Home          State  │
│ Checks   │ Action    Windows lock  │   │ Start   Windows lock │
│          │ Desk       Software     │   │ Desk                 │
│ Settings │ [view]     [view]       │   │ Software             │
│ Support  │ Next session            │   │ Next session         │
└──────────┴─────────────────────────┘   └───────────────────────┘
```

Keep 800×600 usable. Native titlebar owns drag, snap, minimize, maximize and close. Study frame stands in for system chrome. Client area ≥900 logical px uses 210 rail, 36 horizontal gutter, 30 top, 840 max content box. 720–899 uses 174 rail and 22/20 inset. Below 720 use Menu and 16/18. At ≤510 stack pictures and control values. Derive from available client width. Use container queries in the pane and reflow earlier for long labels. Navigation and settings scroll independently with focus clearance for sticky bars. On short windows or large text put the bar in flow. At 320 px no horizontal document scroll. Never hide a feature by width.

Use Segoe UI Variable, Segoe UI, sans-serif. Text in rem relative to 16 px. Title 24/30 semibold, section 18/24 semibold, body and control 15/22 regular, emphasis 15/22 semibold, metadata 13.5/20 regular. Use tabular numbers for timers and Consolas for key chords. Native clock 56/68 medium, date 18/26, critical prompt 20/28 semibold. Scale with window DPI and accessibility text separately without double scaling. Space scale 4, 8, 12, 16, 20, 24, 32, 36 logical px. Within-row gap 10, group gap 24, aligned column gutter 24. Minimum control 36×36, main action and nav 40 high, compact/touch 44×44, row minimum 50 expandable. Never shrink hit regions on scaling.

## Color roles
|CSS variable|Light|Dark|Meaning|
|---|---|---|---|
|--bg-cell|#ffffff|#171e28|Content, menu, dialog|
|--bg-grouped|#f3f6f8|#101620|Rail and page surround|
|--selected|#e1eeff|#233957|Selected navigation and hover|
|--label|#142339|#f1f5fb|Primary text|
|--label-2|#465970|#b8c6d8|Description and metadata|
|--accent|#164fa1|#94c4ff|Action, focus, neutral progress|
|--good|#096346|#7ee1bc|Confirmed positive result only|
|--warn|#874000|#ffca80|Attention, unknown, fallback|
|--bad|#ad2531|#ffabb3|Operation failed|
|--edge|#64768a|#94a9bf|Control outline|
|--line|#d9e1ea|#364555|Decorative divider|
|--on|#FFFFFF|#101620|Primary button text|

[Full computed contrast table](Evidence/Contrast.md) uses the skill’s web-build › Verify procedure. Adopting the skill suggestion of ≥4.5 to 1 for all text. Lowest ordinary text pairing 5.79 to 1. Primary buttons 7.87 and 10.02. Edge minimum 3.97. Default overlay white on #0F1726 measures 17.94. Essential plate white on #101D31 measures 16.91. Use 3 to 1 minimum for focus and meaningful outlines. In forced colors use Canvas, CanvasText, ButtonFace, ButtonText, Highlight and HighlightText. Preserve visible selection and checkmarks. Do not override whole-page forced color adaptation. Do not rely on color or translucency for privacy.

## Component contracts
- **Surfaces.** One pane with flat grouped rows, 1 px dividers. Controls radius 5, illustrative display 6, dialog 8. Native Windows frame uses system radius. Opaque base, no glass over content or secrets. Only menus and dialogs float. Use system shadow or 0 12px 32px black at 12% if rendered in-web. No decorative gradients.
- **Icons.** Original SoftLock line set embedded in the study, 24-unit grid, 1.7 stroke, 19 px inline. Pair with adjacent text and hide decorative glyphs from accessibility tree. No SF Symbols. Tray needs dedicated 16/20/24/32 pixel variants, outline for idle, filled for confirmed, warning mark for unknown, accessible tooltip in every state. A brand icon never certifies protection.
- **Navigation.** Semantic nav with current-page attribute, 3 px inset and weight change. Two levels maximum. Home, Readiness, Lock screen, Unlock methods, Session, Shortcuts, Recovery, Updates, About. Menu opens a labeled modal list in compact view. Preserve selected route, draft and scroll on resize. Heading receives focus on deliberate navigation only. Skip link first.
- **Controls.** Native button, input, select, details, checkbox, range and grouped radios in Svelte 5. Primary filled verb, secondary outlined, tertiary inline text. Hover tint, primary hover underline, pressed inset, focus-visible 3 px accent with 3 px offset. Disabled uses grouped background and secondary ink with adjacent reason. Pending retains width and accessible name, blocks duplicate submission. No hover-only function. Sliders include readable output and numeric keyboard alternative. Use both accessible name and selection for color swatches.
- **Settings.** Label and explanation left, value right, validation after field linked using aria-describedby. Local actions with distinct persistence say so. One pending-changes bar across routes with Apply changes and Discard. Changed-fields dialog for approval. A toggle updates draft unless explicitly marked immediate. Dirty edits clear old success. Never disable support navigation.
- **Dialog.** One task, one dialog. Use native dialog semantics, heading and explanation. Return focus to invoker. Escape cancels, Tab/Shift+Tab stay inside. Focus Cancel for consequential operations. Avoid stacked prompts. Native Windows authentication stays native and must remain reachable. Revoke sensitive display on hide, expiry or state loss.
- **States.** Initial load shows named check and read-only placeholders. Unknown gets persistent warning and remedy. Empty confirmed result offers a useful next action. Error identifies the failed operation and one corrective action. Conflict shows previous, draft and incoming values without secrets. Success uses inline text only on matching completion. Narrator gets polite changes once, assertive only for a new blocking condition. Do not announce periodic polls. Private detail stays in-app. Suppress duplicate notifications across tray and window. No secrets, public note, app names or file paths in toasts.
- **Motion and scaling.** Limit hover tint to 100 ms. No animated progress implying verified advancement. Zero motion under reduced motion. All content remains opaque under reduced transparency. Follow system theme changes live. Test logical 100/125/150/175/200% DPI and text 100/150/200% with mixed monitors, dock, rotation, hotplug and restart. Preserve target rectangles during scale changes. Native LockHost recomputes font metrics and bounds per monitor while retaining coverage. Never scale a single bitmap across displays.
- **Keyboard.** Tab in reading order, arrows for radio and select groups, Space toggles, Enter activates focused action only, Escape backs out of dialogs and previews only. No default global Enter to lock. Keep Windows shortcut conventions, preserve configured app shortcut, and ensure shortcut conflicts are recoverable. Locked input remains the native host's responsibility. Check keyboard-only return and supported assistive paths on physical equipment.

## R5 port rules · approved reference unchanged
Use current Svelte sources in crates/softlock-app/review as a measured implementation sample. Shell hierarchy, paired desk/software explanation, Windows titlebar and keyboard behavior, scalable typography and foreground contrast take priority over screenshot matching. Preserve the original R3 prototype as a historical artifact. Updated implementation requires grouped, visibly labeled color/time controls, separate preflight and active state, and unavailable Start/Setup for unresolved conflicts. Keep the scenario toolbar, synthetic workflow, stories, arbitrary progress and all sample data outside production. See [current slice gates](../../development/assignments/B-03.md) and [measured R4 controls](../../testing/evidence/Narrow.png).

## R6 production acceptance refinements
Apple HIG clarity and hierarchy require one actionable explanation for unknown state. Keep one live announcement owner. Transfer focus to heading after a deliberate navigation, restore invoker only on cancellation. Use compact layout when text no longer fits the rail, including 720 px at 200% text. Preserve system focus and forced colors. Inject localized preview time/date, with explicit preview semantics. Do not ship review state, fabricated method readiness or coverage. [R6 measured examples and corrections](../../development/reviews/PR131-01.md).
