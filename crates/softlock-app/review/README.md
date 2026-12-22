# Isolated UI review
Use the existing app toolchain. From crates/softlock-app run npm ci then cd review. Run ../node_modules/.bin/vite.cmd for the local app. Open /?kit for primitives and / for journeys. Run ../node_modules/.bin/svelte-check.cmd --tsconfig ./tsconfig.json and node review.test.mjs with Edge installed. CHANNEL overrides the Playwright browser channel. The test server uses loopback port 5186. All samples reset on reload. The sole shared asset is the name string. No bridge, secrets or service. This is separate from the production build.

## Control inventory and future ports
|Route|Shipped controls and handoff|
|---|---|
|Home, tray|SoftLock start, Default OS Lock, Open and Quit. Use SL-01 availability and native actions.|
|Readiness|Service, self-check, encryption, coverage and enrollment. Require 01/08 evidence.|
|Lock screen|Modes, colors, opacity, dimming, clock, date, format, hint, message and preview. SL-06 owns true composite vectors.|
|Unlock methods|Hello, password, PIN selection, set/change, view and hide. Keep consent, cooldown and native verification in 03/04.|
|Session|Awake, display, battery, heat, keep online, notify, pause selection, gentle/suspend, exclusions and resumed summary. Advanced hardening includes touch/pen, controllers, prompts, notification banners, accessibility and power button. Requires 05/08.|
|Shortcuts|Chord, startup, Windows+L, inactivity and lid trigger with separate verification. Requires 04/07/08.|
|Recovery|Notices, repair guidance, retry, diagnostic ZIP, run setup. Requires 05/12.|
|Updates|Channel, automatic checks, last check, current/available version, publication date, check, apply and downgrade confirmation. Preserve native file offers and consent.|
|About|Build, terms, service details and protection limits.|
|Setup|Welcome, service and fallback disclosure → method and shortcut → visibility, power and takeover → encryption and test. Production needs SL-01B and 04.|

Follow docs/audits/R3/Design.md for Apple HIG accessibility, layout and onboarding principles. Windows-specific dimensions and color choices are SoftLock decisions. This sample does not attest coverage. Disabled native workflows and summarized device effects are review boundaries, not approved removals.
