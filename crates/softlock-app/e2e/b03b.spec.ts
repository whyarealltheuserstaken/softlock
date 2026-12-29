import { expect, test } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import fs from "node:fs";
import path from "node:path";

const captureDir = process.env.CAPTURE_DIR || "";

test.describe("B-03B production AppShell mount", () => {
  test("Discord-style unsaved changes bar blocks route switches, shakes on attempt, and supports Reset/Save Changes", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1150, height: 820 });
    await page.goto("/");

    // Navigate to Lock screen, edit show-clock -> floating DraftBar appears.
    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
    await expect(page.locator("h1")).toHaveText("Lock screen");
    await page.getByTestId("show-clock").uncheck();
    const unsavedBar = page.getByTestId("unsaved-bar");
    await expect(unsavedBar).toBeVisible();
    await expect(unsavedBar).toContainText("Careful — you have unsaved changes!");

    // DraftBar must float pinned near the bottom of the viewport frame (Discord-style),
    // not buried at the bottom of the document.
    const box = await unsavedBar.boundingBox();
    expect(box).not.toBeNull();
    expect(box!.y + box!.height).toBeGreaterThan(760);
    expect(box!.y + box!.height).toBeLessThanOrEqual(820);

    // Attempting to switch to About service while dirty MUST block navigation and shake/nudge DraftBar!
    await page.locator("aside").getByRole("button", { name: "About service", exact: true }).click();
    await expect(page.locator("h1")).toHaveText("Lock screen");
    await expect(unsavedBar).toContainText("Save or reset your changes before switching pages.");
    await expect(page.getByTestId("show-clock")).not.toBeChecked();

    // Reset restores effective state, hides DraftBar, and unlocks navigation to About service.
    await page.getByRole("button", { name: "Reset", exact: true }).click();
    await expect(page.getByTestId("show-clock")).toBeChecked();
    await expect(unsavedBar).toHaveCount(0);
    await page.locator("aside").getByRole("button", { name: "About service", exact: true }).click();
    await expect(page.locator("h1")).toHaveText("About service");
    await expect(page.getByTestId("about-metadata")).toBeVisible();
    await expect(page.getByTestId("about-app-version")).not.toBeEmpty();

    // Edit again on Lock screen and Save Changes via DraftBar -> persists cleanly.
    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
    await page.getByTestId("show-clock").uncheck();
    await page.getByRole("button", { name: "Save Changes", exact: true }).click();
    await expect(page.getByTestId("settings-saved")).toBeVisible();
    await expect(page.locator("main")).toHaveAttribute("data-show-clock", "off");
  });

  test("D-43 & D-49: keyboard compact navigation, Escape invoker restore, and responsive resize focus preservation", async ({
    page,
  }) => {
    // 1. D-49: Focus About service in wide rail -> shrink to 360px -> focus transfers to Menu.
    await page.setViewportSize({ width: 1050, height: 730 });
    await page.goto("/");
    const aboutRailBtn = page.locator("aside").getByRole("button", { name: "About service", exact: true });
    await aboutRailBtn.focus();
    await page.setViewportSize({ width: 360, height: 730 });
    await page.waitForTimeout(200);
    await expect(page.getByRole("button", { name: "Open navigation menu" })).toBeFocused();

    // Expand back to 1050px while Menu is focused -> restores focus to visible active route in rail.
    await page.setViewportSize({ width: 1050, height: 730 });
    await page.waitForTimeout(200);
    await expect(page.locator('aside button[aria-current="page"]')).toBeFocused();

    // 2. D-43: Compact Menu Escape restores Menu; selecting About service focuses destination H1.
    await page.setViewportSize({ width: 360, height: 730 });
    const menuBtn = page.getByRole("button", { name: "Open navigation menu" });
    await menuBtn.focus();
    await page.keyboard.press("Enter");
    await expect(page.locator("dialog[open]")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(menuBtn).toBeFocused();

    await menuBtn.focus();
    await page.keyboard.press("Enter");
    const aboutMenuBtn = page.locator("dialog[open]").getByRole("button", { name: "About service", exact: true });
    await aboutMenuBtn.focus();
    await page.keyboard.press("Enter");
    await page.waitForTimeout(250);
    await expect(page.locator("h1")).toBeFocused();
    await expect(page.locator("h1")).toHaveText("About service");
  });

  test("D-48: single live-region owner on blocking state and recovery", async ({ page }) => {
    await page.setViewportSize({ width: 1150, height: 800 });
    await page.goto("/");

    // Normal unlocked state: single polite status region.
    await expect(page.locator('[role="status"],[role="alert"]')).toHaveCount(1);

    // Locked state shows alert banner -> AppShell Status turns live=false so no duplicate live regions compete.
    await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));
    await expect(page.getByTestId("locked-banner")).toBeVisible();
    const liveRoles = await page
      .locator('[role="status"],[role="alert"]')
      .evaluateAll((xs) => xs.map((x) => x.getAttribute("role")));
    expect(liveRoles).toEqual(["alert"]);
  });

  test("responsive widths (320/719/720/899/900/1150), 100/200% text, light/dark/forced-colors, axe, and production captures", async ({
    page,
  }) => {
    if (captureDir) fs.mkdirSync(captureDir, { recursive: true });

    for (const theme of ["light", "dark", "forced"] as const) {
      await page.emulateMedia({
        colorScheme: theme === "dark" ? "dark" : "light",
        forcedColors: theme === "forced" ? "active" : "none",
        reducedMotion: "reduce",
      });
      await page.goto("/");

      for (const width of [320, 719, 720, 899, 900, 1150]) {
        await page.setViewportSize({ width, height: 800 });
        for (const fontSize of [100, 200]) {
          await page.evaluate((pct) => (document.documentElement.style.fontSize = `${pct}%`), fontSize);
          const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
          expect(overflow, `overflow at ${theme} ${width}px ${fontSize}%`).toBe(false);
          if (fontSize === 200 && width <= 900) {
            await expect(page.getByRole("button", { name: "Open navigation menu" })).toBeVisible();
          }
        }
        await page.evaluate(() => (document.documentElement.style.fontSize = "100%"));
      }

      // Axe WCAG 2.2 AA scan at 1150px on Status, Lock screen, and About service.
      await page.setViewportSize({ width: 1150, height: 840 });
      for (const route of ["Status", "Lock screen", "About service"]) {
        await page.locator("aside").getByRole("button", { name: route, exact: true }).click();
        const scan = await new AxeBuilder({ page })
          .withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"])
          .analyze();
        expect(scan.violations, `axe violations on ${route} (${theme})`).toEqual([]);

        if (captureDir && theme !== "forced") {
          const slug = route.toLowerCase().replace(/\s+/g, "-");
          await page.screenshot({
            path: path.join(captureDir, `prod-${slug}-${theme}-1150.png`),
            fullPage: true,
          });
        }
      }

      if (captureDir && theme === "light") {
        await page.locator("aside").getByRole("button", { name: "Status", exact: true }).click();
        await page.setViewportSize({ width: 320, height: 760 });
        await page.screenshot({ path: path.join(captureDir, "prod-status-light-320.png"), fullPage: true });
      }
      if (captureDir && theme === "forced") {
        await page.setViewportSize({ width: 720, height: 760 });
        await page.evaluate(() => (document.documentElement.style.fontSize = "200%"));
        await page.screenshot({ path: path.join(captureDir, "prod-forced-720-200pct.png"), fullPage: true });
        await page.evaluate(() => (document.documentElement.style.fontSize = "100%"));
      }
    }
  });

  test("D-1 family & D-53: real TauriBridge offline/disconnected shows unknown status (never green/on) and real app version with Unavailable service", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.setViewportSize({ width: 1050, height: 760 });
    await page.goto("/");

    // Without Tauri IPC: status MUST be unknown (never "is on"), service stopped, controls conservatively disabled.
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("status-line")).not.toContainText("is on");
    await expect(page.getByTestId("service-line")).toContainText("Service unavailable");
    await expect(page.getByTestId("locked-banner")).toContainText("Can’t confirm protection. Stay at this PC");
    await expect(page.getByTestId("pin")).toBeDisabled();
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.getByTestId("autostart-toggle")).toBeDisabled();

    // About metadata MUST show real built package version (0.2.0), NEVER fictional 0.1.0, and service Unavailable.
    await page.locator("aside").getByRole("button", { name: "About service", exact: true }).click();
    await expect(page.getByTestId("about-app-version")).toHaveText("0.2.0");
    await expect(page.getByTestId("about-service-version")).toHaveText("Unavailable");

    if (captureDir) {
      fs.mkdirSync(captureDir, { recursive: true });
      await page.screenshot({ path: path.join(captureDir, "prod-offline-about-light-1050.png"), fullPage: true });
      await page.locator("aside").getByRole("button", { name: "Status", exact: true }).click();
      await page.screenshot({ path: path.join(captureDir, "prod-offline-status-light-1050.png"), fullPage: true });
    }
  });

  test("D-1 & D-53: delayed initial owner_view cannot overwrite disconnect event or restore stale version", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: null,
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__OLD__ = null;
      w.__PUSH_OWNER__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...dto, seq: ++seq, ...val } });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return new Promise((resolve) => {
                w.__OLD__ = () =>
                  resolve({ ...dto, locked: true, state: "Locked", service_version: "older" });
              });
            case "get_autostart":
              throw new Error("fixture");
            case "update_state":
              return upd;
            case "get_settings":
              return {
                lock: {
                  hotkey: "Ctrl+Alt+Shift+L",
                  display: "opaque",
                  dim_percent: 60,
                  show_clock: true,
                  clock_24h: true,
                  show_date: true,
                  show_unlock_hint: true,
                  background_color: "#0F1726",
                  text_color: "#FFFFFF",
                  text_opacity: 100,
                  message: "",
                },
                unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
                keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
                pause: { enabled: false, apps: [] },
                hardening: { power_button: "keep_as_is" },
                takeover: { enabled: false },
                updates: { channel: "stable", auto_check: true },
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await page.waitForFunction(() => {
      const w = window as unknown as { __OLD__: unknown; __PUSH_OWNER__: unknown };
      return Boolean(w.__OLD__ && w.__PUSH_OWNER__);
    });

    await page.evaluate(() => {
      const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
      w.__PUSH_OWNER__({ service_running: false, locked: true, state: "Unknown" });
    });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.getByTestId("autostart-toggle")).toBeDisabled();

    // Release delayed initial owner_view carrying old locked state and stale service_version -> MUST be rejected.
    await page.evaluate(() => {
      const w = window as unknown as { __OLD__: () => void };
      w.__OLD__();
    });
    await page.waitForTimeout(200);
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("status-line")).not.toContainText("is on");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();
  });

  test("D-1 & D-53: out-of-order and contradictory snapshots stay unknown with lock and startup disabled", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: null,
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__PUSH_OWNER__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...dto, seq: ++seq, ...val } });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return dto;
            case "get_autostart":
              return true;
            case "update_state":
              return upd;
            case "get_settings":
              return {
                lock: {
                  hotkey: "Ctrl+Alt+Shift+L",
                  display: "opaque",
                  dim_percent: 60,
                  show_clock: true,
                  clock_24h: true,
                  show_date: true,
                  show_unlock_hint: true,
                  background_color: "#0F1726",
                  text_color: "#FFFFFF",
                  text_opacity: 100,
                  message: "",
                },
                unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
                keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
                pause: { enabled: false, apps: [] },
                hardening: { power_button: "keep_as_is" },
                takeover: { enabled: false },
                updates: { channel: "stable", auto_check: true },
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");

    const push = async (patch: Record<string, unknown>) => {
      await page.evaluate((val) => {
        const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
        w.__PUSH_OWNER__(val);
      }, patch);
    };

    // seq 10: valid connected Unlocked with service_version 1.2.3
    await push({ seq: 10, service_version: "1.2.3" });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("1.2.3");
    await expect(page.getByTestId("lock")).toBeEnabled();
    await expect(page.getByTestId("autostart-toggle")).toBeEnabled();

    // seq 11: disconnect -> unknown, version cleared, lock & startup disabled
    await push({ seq: 11, service_running: false, locked: true, state: "Unknown" });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.getByTestId("autostart-toggle")).toBeDisabled();

    // seq 9 (out-of-order stale): MUST NOT overwrite disconnect or restore OLD version
    await push({ seq: 9, service_version: "OLD", locked: true, state: "Locked" });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();

    // seq 12: reconnect Unlocked 1.2.4
    await push({ seq: 12, service_version: "1.2.4" });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("1.2.4");
    await expect(page.getByTestId("lock")).toBeEnabled();

    // seq 13: confirmed Locked
    await push({ seq: 13, state: "Locked", locked: true });
    await expect(page.getByTestId("status-line")).toContainText("coverage unverified");
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.getByTestId("autostart-toggle")).toBeDisabled();

    // seq 14: contradictory (state=Locked, locked=false) -> MUST be unknown, editing=off
    await push({ seq: 14, state: "Locked", locked: false });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.locator("main")).toHaveAttribute("data-editing", "off");
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.getByTestId("autostart-toggle")).toBeDisabled();

    // seq 15: unknown with locked=false -> MUST stay unknown, editing=off
    await push({ seq: 15, state: "Unknown", locked: false });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.locator("main")).toHaveAttribute("data-editing", "off");
    await expect(page.getByTestId("lock")).toBeDisabled();

    // seq 16: contradictory transitional (state=Arming, locked=false) -> MUST stay unknown, editing=off
    await push({ seq: 16, state: "Arming", locked: false });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.locator("main")).toHaveAttribute("data-editing", "off");
    await expect(page.getByTestId("lock")).toBeDisabled();

    // seq 17: offline -> unknown, lock & startup disabled
    await push({ seq: 17, service_running: false, locked: true, state: "Unknown" });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.getByTestId("autostart-toggle")).toBeDisabled();
  });

  test("B-03C: context-sensitive Lock screen disclosure, live preview accuracy, and paired Home cards", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1150, height: 780 });
    await page.goto("/");

    // C1 Home: paired At the desk / Compatible software cards visible without fictional values
    await expect(page.getByRole("heading", { name: "At the desk" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Compatible software" })).toBeVisible();

    // C3 & C4 Lock screen: dim-percent hidden under Opaque, shown under Dimmed, value preserved
    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
    await expect(page.getByTestId("dim-percent")).toHaveCount(0);
    await expect(page.getByTestId("preview-contrast")).toBeVisible();
    await expect(page.getByTestId("preview-date")).not.toHaveText("Saturday, December 12");

    await page.getByTestId("display-dimmed").check();
    await expect(page.getByTestId("dim-percent")).toBeVisible();
    await page.getByTestId("dim-percent").fill("45");
    await page.getByTestId("dim-percent").dispatchEvent("input");
    await expect(page.getByTestId("dim-percent-value")).toHaveText("45%");

    // Switching to See-through hides bg-color and dim-percent; returning to Dimmed preserves 45%
    await page.getByTestId("display-transparent").check();
    await expect(page.getByTestId("dim-percent")).toHaveCount(0);
    await expect(page.getByTestId("bg-color")).toHaveCount(0);

    await page.getByTestId("display-dimmed").check();
    await expect(page.getByTestId("dim-percent-value")).toHaveText("45%");
  });

  test("D-57 (states10): exhaustive phase mapping never labels transitional or unknown states as Ready", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: "0.1.11",
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__PUSH_OWNER__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...dto, seq: ++seq, ...val } });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return dto;
            case "get_autostart":
              return true;
            case "update_state":
              return upd;
            case "get_settings":
              return {
                lock: {
                  hotkey: "Ctrl+Alt+Shift+L",
                  display: "opaque",
                  dim_percent: 60,
                  show_clock: true,
                  clock_24h: true,
                  show_date: true,
                  show_unlock_hint: true,
                  background_color: "#0F1726",
                  text_color: "#FFFFFF",
                  text_opacity: 100,
                  message: "",
                },
                unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
                keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
                pause: { enabled: false, apps: [] },
                hardening: { power_button: "keep_as_is" },
                takeover: { enabled: false },
                updates: { channel: "stable", auto_check: true },
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await expect(page.locator(".sl-home-title-row")).toContainText("Ready");
    await expect(page.getByTestId("lock")).toBeEnabled();

    const cases: Array<[string, string, boolean]> = [
      ["Arming", "Arming", false],
      ["Locked", "Lock reported", false],
      ["Unlocking", "Unlocking", false],
      ["FailingClosed", "Switching to Windows lock", false],
      ["OsLocked", "Windows lock active", false],
      ["Recovering", "Recovering", false],
      ["Unknown", "Status unknown", false],
      ["Unlocked", "Ready", true],
    ];
    let s = 2;
    for (const [state, expectedBadge, lockEnabled] of cases) {
      await page.evaluate(
        ([seq, st]) => {
          const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
          w.__PUSH_OWNER__({ seq, service_running: st !== "Unknown", locked: st !== "Unlocked", state: st });
        },
        [s++, state] as const,
      );
      await expect(page.locator(".sl-home-title-row")).toContainText(expectedBadge);
      if (state !== "Unlocked") {
        await expect(page.locator(".sl-home-title-row")).not.toContainText("Ready");
      }
      if (lockEnabled) {
        await expect(page.getByTestId("lock")).toBeEnabled();
      } else {
        await expect(page.getByTestId("lock")).toBeDisabled();
      }
    }
  });

  test("D-58 (dirty10): Home displays authoritative effective settings and disables Lock while unsaved drafts exist", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1150, height: 800 });
    await page.goto("/");

    // Initial effective state: Opaque, Ctrl+Alt+Shift+L, Lock enabled
    await expect(page.locator(".sl-scene-plate")).toHaveText("Opaque");
    await expect(page.locator(".sl-home-sentence")).toContainText("Ctrl+Alt+Shift+L");
    await expect(page.getByTestId("lock")).toBeEnabled();

    // Edit display to See-through and hotkey to Ctrl+Alt+Shift+K WITHOUT saving
    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
    await page.getByTestId("display-transparent").check();
    await page.getByTestId("lock-hotkey").fill("Ctrl+Alt+Shift+K");

    // Attempting to return to Status with unsaved changes is blocked and nudges DraftBar.
    await page.locator("aside").getByRole("button", { name: "Status", exact: true }).click();
    await expect(page.locator("h1")).toHaveText("Lock screen");
    await expect(page.getByTestId("unsaved-bar")).toContainText("Save or reset your changes before switching pages.");

    // Resetting restores clean effective state, allows returning to Status, and shows Ready & Lock enabled.
    await page.getByRole("button", { name: "Reset", exact: true }).click();
    await page.locator("aside").getByRole("button", { name: "Status", exact: true }).click();
    await expect(page.locator(".sl-scene-plate")).toHaveText("Opaque");
    await expect(page.locator(".sl-home-sentence")).toContainText("Ctrl+Alt+Shift+L");
    await expect(page.locator(".sl-home-sentence")).not.toContainText("Ctrl+Alt+Shift+K");
    await expect(page.locator(".sl-home-title-row")).toContainText("Ready");
    await expect(page.getByTestId("lock")).toBeEnabled();
  });

  test("D-57 (pending11): pending get_settings blocks Ready, default cover claims, and Lock until effective settings load", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      const dto = {
        seq: 1,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: "0.1.11",
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const w = window as unknown as Record<string, unknown>;
      w.__RESOLVE_SETTINGS__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: () => 0,
        invoke: async (cmd: string) => {
          switch (cmd) {
            case "plugin:event|listen":
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return dto;
            case "get_autostart":
              return true;
            case "update_state":
              return upd;
            case "get_settings":
              return new Promise((resolve) => {
                w.__RESOLVE_SETTINGS__ = () =>
                  resolve({
                    lock: {
                      hotkey: "Ctrl+Alt+Shift+Q",
                      display: "dimmed",
                      dim_percent: 55,
                      show_clock: true,
                      clock_24h: true,
                      show_date: true,
                      show_unlock_hint: true,
                      background_color: "#0F1726",
                      text_color: "#FFFFFF",
                      text_opacity: 100,
                      message: "",
                    },
                    unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
                    keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
                    pause: { enabled: false, apps: [] },
                    hardening: { power_button: "keep_as_is" },
                    takeover: { enabled: false },
                    updates: { channel: "stable", auto_check: true },
                  });
              });
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await page.waitForFunction(() =>
      Boolean((window as unknown as { __RESOLVE_SETTINGS__: unknown }).__RESOLVE_SETTINGS__),
    );

    // While get_settings is pending: MUST NOT show Ready, MUST NOT show default Opaque cover, Lock MUST be disabled!
    await expect(page.locator(".sl-home-title-row")).toContainText("Loading settings");
    await expect(page.locator(".sl-home-title-row")).not.toContainText("Ready");
    await expect(page.locator(".sl-scene-plate")).toHaveText("Loading");
    await expect(page.getByTestId("lock")).toBeDisabled();

    // Once get_settings resolves: shows actual loaded Dimmed + Ctrl+Alt+Shift+Q and enables Lock!
    await page.evaluate(() =>
      (window as unknown as { __RESOLVE_SETTINGS__: () => void }).__RESOLVE_SETTINGS__(),
    );
    await expect(page.locator(".sl-home-title-row")).toContainText("Ready");
    await expect(page.locator(".sl-scene-plate")).toHaveText("Dimmed");
    await expect(page.locator(".sl-home-sentence")).toContainText("Ctrl+Alt+Shift+Q");
    await expect(page.getByTestId("lock")).toBeEnabled();
  });

  test("D-57 (orderC1): single initial get_settings call and monotonic read fencing across reconnect overlap, failure, and disconnect", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: "0.1.11",
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const baseSettings = {
        lock: {
          hotkey: "Ctrl+Alt+Shift+L",
          display: "opaque",
          dim_percent: 60,
          show_clock: true,
          clock_24h: true,
          show_date: true,
          show_unlock_hint: true,
          background_color: "#0F1726",
          text_color: "#FFFFFF",
          text_opacity: 100,
          message: "",
        },
        unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
        keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
        pause: { enabled: false, apps: [] },
        hardening: { power_button: "keep_as_is" },
        takeover: { enabled: false },
        updates: { channel: "stable", auto_check: true },
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__Q__ = [] as ((mode: string) => void)[];
      w.__PUSH_OWNER__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...dto, seq: ++seq, ...val } });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return dto;
            case "get_autostart":
              return true;
            case "update_state":
              return upd;
            case "get_settings":
              return new Promise((resolve, reject) => {
                (w.__Q__ as ((mode: string) => void)[]).push((mode: string) =>
                  mode === "fail"
                    ? reject(new Error("settings read failed"))
                    : resolve({ ...baseSettings, lock: { ...baseSettings.lock, display: mode } }),
                );
              });
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await page.waitForFunction(() => ((window as unknown as { __Q__: unknown[] }).__Q__?.length ?? 0) >= 1);
    await page.waitForTimeout(200);

    // 1. Single owner of initial settings load -> exactly 1 initial get_settings call, Lock disabled while pending.
    expect(await page.evaluate(() => (window as unknown as { __Q__: unknown[] }).__Q__.length)).toBe(1);
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.locator(".sl-home-sentence")).toContainText("Loading current effective settings");

    // 2. Controlled reconnect overlap: disconnect + reconnect launches call #2 while call #1 is still in flight.
    await page.evaluate(() => {
      const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
      w.__PUSH_OWNER__({ state: "Unknown", transport: "disconnected", service_running: false, locked: true });
      w.__PUSH_OWNER__({});
    });
    await page.waitForFunction(() => ((window as unknown as { __Q__: unknown[] }).__Q__?.length ?? 0) === 2);

    // Resolve newer read #2 as opaque -> Ready with Opaque cover and Lock enabled.
    await page.evaluate(() => (window as unknown as { __Q__: ((m: string) => void)[] }).__Q__[1]("opaque"));
    await expect(page.getByTestId("lock")).toBeEnabled();
    await expect(page.locator(".sl-home-sentence")).toContainText("Opaque cover");

    // Resolve superseded older read #1 as transparent -> MUST NOT overwrite Opaque cover!
    await page.evaluate(() => (window as unknown as { __Q__: ((m: string) => void)[] }).__Q__[0]("transparent"));
    await page.waitForTimeout(160);
    await expect(page.getByTestId("lock")).toBeEnabled();
    await expect(page.locator(".sl-home-sentence")).toContainText("Opaque cover");
    await expect(page.locator(".sl-home-sentence")).not.toContainText("See-through");

    // 3. Disconnect -> reconnect -> settings read fails -> unavailable and Lock disabled.
    await page.evaluate(() => {
      const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
      w.__PUSH_OWNER__({ state: "Unknown", transport: "disconnected", service_running: false, locked: true });
    });
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.locator(".sl-home-sentence")).toContainText("unavailable");

    await page.evaluate(() => {
      const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
      w.__PUSH_OWNER__({});
    });
    await page.waitForFunction(() => ((window as unknown as { __Q__: unknown[] }).__Q__?.length ?? 0) === 3);
    await page.evaluate(() => (window as unknown as { __Q__: ((m: string) => void)[] }).__Q__[2]("fail"));
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.locator(".sl-home-sentence")).toContainText("unavailable");

    // 4. Reconnect -> disconnect before read #4 resolves -> late response MUST NOT resurrect Ready.
    await page.evaluate(() => {
      const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
      w.__PUSH_OWNER__({});
    });
    await page.waitForFunction(() => ((window as unknown as { __Q__: unknown[] }).__Q__?.length ?? 0) === 4);
    await page.evaluate(() => {
      const w = window as unknown as {
        __PUSH_OWNER__: (v: Record<string, unknown>) => void;
        __Q__: ((m: string) => void)[];
      };
      w.__PUSH_OWNER__({ state: "Unknown", transport: "disconnected", service_running: false, locked: true });
      w.__Q__[3]("opaque");
    });
    await page.waitForTimeout(160);
    await expect(page.getByTestId("lock")).toBeDisabled();
    await expect(page.locator(".sl-home-sentence")).toContainText("unavailable");
  });

  test("D-57 (save): obsolete save_settings completion or failure after disconnect/reconnect cannot overwrite fresh settings or clear unsaved draft", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: "0.1.11",
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const baseSettings = {
        lock: {
          hotkey: "Ctrl+Alt+Shift+L",
          display: "opaque",
          dim_percent: 60,
          show_clock: true,
          clock_24h: true,
          show_date: true,
          show_unlock_hint: true,
          background_color: "#0F1726",
          text_color: "#FFFFFF",
          text_opacity: 100,
          message: "",
        },
        unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
        keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
        pause: { enabled: false, apps: [] },
        hardening: { power_button: "keep_as_is" },
        takeover: { enabled: false },
        updates: { channel: "stable", auto_check: true },
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__PUSH_OWNER__ = null;
      w.__FINISH_SAVE__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...dto, seq: ++seq, ...val } });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return dto;
            case "get_autostart":
              return true;
            case "update_state":
              return upd;
            case "get_settings":
              return structuredClone(baseSettings);
            case "save_settings":
              return new Promise((resolve) => {
                w.__FINISH_SAVE__ = () =>
                  resolve({ applied: true, settings: args?.settings, errors: [] });
              });
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.setViewportSize({ width: 1150, height: 800 });
    await page.goto("/");
    await expect(page.getByTestId("lock")).toBeEnabled();

    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
    await page.getByTestId("display-transparent").check();
    await page.getByTestId("lock-hotkey").fill("Ctrl+Alt+Shift+K");
    await page.getByTestId("save-settings").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __FINISH_SAVE__: unknown }).__FINISH_SAVE__));

    await page.locator("aside").getByRole("button", { name: "Status", exact: true }).click();
    await page.evaluate(() => {
      const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
      w.__PUSH_OWNER__({ state: "Unknown", transport: "disconnected", service_running: false, locked: true });
    });
    await expect(page.getByTestId("lock")).toBeDisabled();

    await page.evaluate(() => {
      const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
      w.__PUSH_OWNER__({});
    });
    await expect(page.locator(".sl-home-sentence")).toContainText("Opaque");
    await expect(page.getByTestId("lock")).toBeDisabled();

    // Release obsolete save_settings completion -> MUST NOT overwrite Opaque or enable Lock!
    await page.evaluate(() => (window as unknown as { __FINISH_SAVE__: () => void }).__FINISH_SAVE__());
    await page.waitForTimeout(200);
    await expect(page.locator(".sl-home-sentence")).toContainText("Opaque");
    await expect(page.locator(".sl-home-sentence")).not.toContainText("See-through");
    await expect(page.getByTestId("lock")).toBeDisabled();
  });
  test("D-1 & D-53 (restart9): fences delayed lock_from_app replies/errors, rejects contradictory equal-seq duplicates, and respects publisher epochs", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: null,
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__PUSH_OWNER__ = null;
      w.__LATE_LOCK__ = null;
      w.__FAIL_LOCK__ = null;
      let lockCalls = 0;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...dto, seq: ++seq, ...val } });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return dto;
            case "get_autostart":
              throw new Error("fixture");
            case "update_state":
              return upd;
            case "get_settings":
              return {
                lock: {
                  hotkey: "Ctrl+Alt+Shift+L",
                  display: "opaque",
                  dim_percent: 60,
                  show_clock: true,
                  clock_24h: true,
                  show_date: true,
                  show_unlock_hint: true,
                  background_color: "#0F1726",
                  text_color: "#FFFFFF",
                  text_opacity: 100,
                  message: "",
                },
                unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
                keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
                pause: { enabled: false, apps: [] },
                hardening: { power_button: "keep_as_is" },
                takeover: { enabled: false },
                updates: { channel: "stable", auto_check: true },
              };
            case "lock_from_app":
              lockCalls++;
              if (lockCalls === 1) {
                return new Promise((resolve) => {
                  w.__LATE_LOCK__ = () =>
                    resolve({
                      ...dto,
                      seq: undefined,
                      state: "Locked",
                      locked: true,
                      service_version: "obsolete",
                    });
                });
              }
              return new Promise((_, reject) => {
                w.__FAIL_LOCK__ = () => reject(new Error("late transport timeout"));
              });
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");

    const push = async (patch: Record<string, unknown>) => {
      await page.evaluate((val) => {
        const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
        w.__PUSH_OWNER__(val);
      }, patch);
    };

    // 1. Delayed unsequenced lock_from_app reply after disconnect MUST NOT resurrect Locked or obsolete version.
    await page.getByTestId("lock").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __LATE_LOCK__: unknown }).__LATE_LOCK__));
    await push({ seq: undefined, locked: true, service_running: false, state: "Unknown" });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await page.evaluate(() => (window as unknown as { __LATE_LOCK__: () => void }).__LATE_LOCK__());
    await page.waitForTimeout(150);
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();

    // 2. Monotonic sequence across disconnect: lower seq=1 without new publisher epoch MUST stay suppressed.
    await push({ seq: 50, state: "Locked", locked: true, service_version: "prior" });
    await expect(page.getByTestId("status-line")).toContainText("coverage unverified");
    await push({ seq: 51, state: "Unknown", locked: true, service_running: false });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await push({ seq: 1, service_version: "restarted" });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");

    // 3. Advancing seq=52 recovers, contradictory seq=53 fails closed, seq=54 recovers.
    await push({ seq: 52, service_version: "next" });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("next");
    await push({ seq: 53, state: "Locked", locked: false });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await push({ seq: 54, service_version: "recovered" });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("recovered");

    // 4. Contradictory duplicate at same seq=54 MUST fail closed instead of adopting duplicate Locked state.
    await push({ seq: 54, service_version: "duplicate", state: "Locked", locked: true });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();

    // 5. Untagged channel rejects unsolicited tagged ordinary events (cannot hijack untagged contract).
    await push({ publisher_id: "unannounced", seq: 1, service_version: "hijack" });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();
  });

  test("D-56 (epochC1): binds publisher replacement to trusted session init, rejects unannounced/retired/malformed/untagged events", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let ownerDto: Record<string, unknown> = {
        publisher_id: "pub-A",
        seq: 60,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: "valid-A",
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__PUSH_OWNER__ = null;
      w.__PUSH_SESSION__ = null;
      w.__SET_OWNER_DTO__ = (next: Record<string, unknown>) => {
        ownerDto = { ...ownerDto, ...next };
      };
      w.__FAIL_LOCK__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...ownerDto, ...val } });
              }
              if (args?.event === "owner-session") {
                const handler = args.handler as number;
                w.__PUSH_SESSION__ = () => callbacks[handler]({ event: "owner-session", payload: null });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return { ...ownerDto };
            case "get_autostart":
              throw new Error("fixture");
            case "update_state":
              return upd;
            case "get_settings":
              return {
                lock: {
                  hotkey: "Ctrl+Alt+Shift+L",
                  display: "opaque",
                  dim_percent: 60,
                  show_clock: true,
                  clock_24h: true,
                  show_date: true,
                  show_unlock_hint: true,
                  background_color: "#0F1726",
                  text_color: "#FFFFFF",
                  text_opacity: 100,
                  message: "",
                },
                unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
                keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
                pause: { enabled: false, apps: [] },
                hardening: { power_button: "keep_as_is" },
                takeover: { enabled: false },
                updates: { channel: "stable", auto_check: true },
              };
            case "lock_from_app":
              return new Promise((_, reject) => {
                w.__FAIL_LOCK__ = () => reject(new Error("late transport timeout"));
              });
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("valid-A");

    const push = async (patch: Record<string, unknown>) => {
      await page.evaluate((val) => {
        const w = window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void };
        w.__PUSH_OWNER__(val);
      }, patch);
    };

    // Unsolicited ordinary event from previously unseen publisher MUST NOT replace pub-A.
    await push({ publisher_id: "unannounced", seq: 1, service_version: "spoof-before-restart" });
    await expect(page.getByTestId("service-version")).toHaveText("valid-A");

    // Start an in-flight lock_from_app on pub-A, then model legitimate restart via trusted session establishment.
    await page.getByTestId("lock").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __FAIL_LOCK__: unknown }).__FAIL_LOCK__));
    await page.evaluate(() => {
      const w = window as unknown as {
        __SET_OWNER_DTO__: (next: Record<string, unknown>) => void;
        __PUSH_SESSION__: () => void;
      };
      w.__SET_OWNER_DTO__({ publisher_id: "pub-B", seq: 1, service_version: "valid-B" });
      w.__PUSH_SESSION__();
    });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("valid-B");

    // Late failure from pub-A lock_from_app MUST NOT fail-close pub-B.
    await page.evaluate(() => (window as unknown as { __FAIL_LOCK__: () => void }).__FAIL_LOCK__());
    await page.waitForTimeout(150);
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("valid-B");

    // Retired pub-A event MUST be ignored even with a higher sequence.
    await push({ publisher_id: "pub-A", seq: 61, state: "Locked", locked: true, service_version: "obsolete-A" });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("valid-B");

    // Malformed sequence (seq=-1) fails closed without retiring pub-B; valid pub-B seq=2 recovers.
    await push({ publisher_id: "pub-C", seq: -1, service_version: "malformed" });
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("lock")).toBeDisabled();
    await push({ publisher_id: "pub-B", seq: 2, service_version: "valid-B2" });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("valid-B2");
    await expect(page.getByTestId("lock")).toBeEnabled();

    // Untagged event MUST NOT hijack an established tagged publisher channel.
    await push({ publisher_id: undefined, seq: 1, service_version: "untagged", state: "Locked", locked: true });
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("service-version")).toHaveText("valid-B2");
    await expect(page.getByTestId("lock")).toBeEnabled();

    // D-56 (epochC1): active Locked pub-B MUST NOT be displaced by empty, whitespace, space-prefixed,
    // or canonical-but-unannounced publisher events; subsequent real pub-B Locked event MUST succeed.
    await push({ publisher_id: "pub-B", seq: 3, state: "Locked", locked: true, service_version: "current" });
    await expect(page.getByTestId("status-line")).toContainText("coverage unverified");
    await expect(page.getByTestId("service-version")).toHaveText("current");
    await expect(page.getByTestId("lock")).toBeDisabled();

    for (const bad of [
      { publisher_id: "", seq: 1, service_version: "empty" },
      { publisher_id: " ", seq: 1, service_version: "blank" },
      { publisher_id: " x", seq: 1, service_version: "invalid" },
      { publisher_id: "unannounced", seq: 1, service_version: "unannounced-blank" },
    ]) {
      await push(bad);
      await expect(page.getByTestId("status-line")).toContainText("coverage unverified");
      await expect(page.getByTestId("service-version")).toHaveText("current");
      await expect(page.getByTestId("lock")).toBeDisabled();
    }

    await push({ publisher_id: "pub-B", seq: 4, state: "Locked", locked: true, service_version: "real" });
    await expect(page.getByTestId("status-line")).toContainText("coverage unverified");
    await expect(page.getByTestId("service-version")).toHaveText("real");
    await expect(page.getByTestId("lock")).toBeDisabled();
  });

  test("D-56 (session): rejected unrelated events do not invalidate in-flight trusted establishment; overlapping restarts and active disconnect fence correctly", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });

    await page.addInitScript(() => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: null,
        last_self_check_utc_ms: null,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: "Ctrl+Alt+Shift+L",
      };
      const upd = {
        channel: "stable",
        auto_check: true,
        status: "idle",
        current_version: "0.1.11",
        available_version: null,
        notes: "",
        is_downgrade: false,
        error: null,
      };
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__Q__ = null;
      w.__RESTART__ = null;
      w.__PUSH_OWNER__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "owner-session") {
                const handler = args.handler as number;
                w.__RESTART__ = () => callbacks[handler]({ event: "owner-session", payload: null });
              }
              if (args?.event === "owner-view") {
                const handler = args.handler as number;
                w.__PUSH_OWNER__ = (val: Record<string, unknown>) =>
                  callbacks[handler]({ event: "owner-view", payload: { ...dto, seq: ++seq, ...val } });
              }
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              if (!w.__Q__) {
                w.__Q__ = [];
                return { ...dto, publisher_id: "A", service_version: "A" };
              }
              return new Promise((resolve) => {
                (w.__Q__ as ((id: string) => void)[]).push((id: string) =>
                  resolve({ ...dto, publisher_id: id, service_version: id }),
                );
              });
            case "get_autostart":
              throw new Error("fixture");
            case "update_state":
              return upd;
            case "get_settings":
              return {
                lock: {
                  hotkey: "Ctrl+Alt+Shift+L",
                  display: "opaque",
                  dim_percent: 60,
                  show_clock: true,
                  clock_24h: true,
                  show_date: true,
                  show_unlock_hint: true,
                  background_color: "#0F1726",
                  text_color: "#FFFFFF",
                  text_opacity: 100,
                  message: "",
                },
                unlock: { methods: ["windows_hello", "softlock_pin"], softlock_pin_enabled: true },
                keep_awake: { keep_display_on: "auto", battery_floor_percent: 15, heat_check: "auto" },
                pause: { enabled: false, apps: [] },
                hardening: { power_button: "keep_as_is" },
                takeover: { enabled: false },
                updates: { channel: "stable", auto_check: true },
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    });

    await page.goto("/");
    await expect(page.getByTestId("service-version")).toHaveText("A");

    const restart = async (n: number) => {
      await page.evaluate(() => (window as unknown as { __RESTART__: () => void }).__RESTART__());
      await page.waitForFunction(
        (expected) => ((window as unknown as { __Q__: unknown[] }).__Q__?.length ?? 0) === expected,
        n,
      );
    };

    // Overlapping restarts: newer B wins, obsolete older establishment discarded.
    await restart(1);
    await restart(2);
    await page.evaluate(() => (window as unknown as { __Q__: ((id: string) => void)[] }).__Q__[1]("B"));
    await expect(page.getByTestId("service-version")).toHaveText("B");
    await page.evaluate(() => (window as unknown as { __Q__: ((id: string) => void)[] }).__Q__[0]("obsolete"));
    await page.waitForTimeout(150);
    await expect(page.getByTestId("service-version")).toHaveText("B");

    // Rejected unrelated event during transition to C MUST NOT invalidate trusted C establishment.
    await restart(3);
    await page.evaluate(() => {
      const w = window as unknown as {
        __PUSH_OWNER__: (v: Record<string, unknown>) => void;
        __Q__: ((id: string) => void)[];
      };
      w.__PUSH_OWNER__({ publisher_id: "other", seq: 4 });
      w.__Q__[2]("C");
    });
    await expect(page.getByTestId("service-version")).toHaveText("C");
    await expect(page.getByTestId("lock")).toBeEnabled();

    // Trusted restart with the same publisher and sequence must reload settings.
    await restart(4);
    await page.evaluate(() => (window as unknown as { __Q__: ((id: string) => void)[] }).__Q__[3]("C"));
    await expect(page.getByTestId("service-version")).toHaveText("C");
    await expect(page.getByTestId("lock")).toBeEnabled();

    // Active publisher C disconnect invalidates in-flight D establishment -> stays unknown/disabled.
    await restart(5);
    await page.evaluate(() => {
      const w = window as unknown as {
        __PUSH_OWNER__: (v: Record<string, unknown>) => void;
        __Q__: ((id: string) => void)[];
      };
      w.__PUSH_OWNER__({
        publisher_id: "C",
        seq: 5,
        service_running: false,
        locked: true,
        state: "Unknown",
        transport: "disconnected",
      });
      w.__Q__[4]("D");
    });
    await page.waitForTimeout(150);
    await expect(page.getByTestId("status-line")).toContainText("Protection unknown");
    await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
    await expect(page.getByTestId("lock")).toBeDisabled();
  });
});
