import { expect, test } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import fs from "node:fs";
import path from "node:path";

const captureDir = process.env.CAPTURE_DIR || "";

test.describe("B-03B production AppShell mount", () => {
  test("preserves unsaved draft across route round-trips and supports explicit Discard/Apply via DraftBar", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1150, height: 820 });
    await page.goto("/");

    // Navigate to Lock screen, edit show-clock -> DraftBar appears.
    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
    await expect(page.locator("h1")).toHaveText("Lock screen");
    await page.getByTestId("show-clock").uncheck();
    await expect(page.getByRole("region", { name: "Unsaved changes" })).toBeVisible();

    // Round-trip through About service -> draft and DraftBar MUST stay preserved!
    await page.locator("aside").getByRole("button", { name: "About service", exact: true }).click();
    await expect(page.locator("h1")).toHaveText("About service");
    await expect(page.getByTestId("about-metadata")).toBeVisible();
    await expect(page.getByTestId("about-app-version")).not.toBeEmpty();
    await expect(page.getByRole("region", { name: "Unsaved changes" })).toBeVisible();

    // Return to Lock screen -> unchecked show-clock edit is still intact.
    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
    await expect(page.getByTestId("show-clock")).not.toBeChecked();

    // Discard restores effective state and hides DraftBar.
    await page.getByRole("button", { name: "Discard", exact: true }).click();
    await expect(page.getByTestId("show-clock")).toBeChecked();
    await expect(page.getByRole("region", { name: "Unsaved changes" })).toHaveCount(0);

    // Edit again and Apply via DraftBar -> persists cleanly.
    await page.getByTestId("show-clock").uncheck();
    await page.getByRole("button", { name: "Apply changes", exact: true }).click();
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
    await expect(page.getByTestId("status-line")).toContainText("status unknown");
    await expect(page.getByTestId("status-line")).not.toContainText("is on");
    await expect(page.getByTestId("service-line")).toContainText("Service not running");
    await expect(page.getByTestId("locked-banner")).toContainText("Protection status is unknown");
    await expect(page.getByTestId("pin")).toBeDisabled();

    // About metadata MUST show real built package version (0.1.11), NEVER fictional 0.1.0, and service Unavailable.
    await page.locator("aside").getByRole("button", { name: "About service", exact: true }).click();
    await expect(page.getByTestId("about-app-version")).toHaveText("0.1.11");
    await expect(page.getByTestId("about-service-version")).toHaveText("Unavailable");

    if (captureDir) {
      fs.mkdirSync(captureDir, { recursive: true });
      await page.screenshot({ path: path.join(captureDir, "prod-offline-about-light-1050.png"), fullPage: true });
      await page.locator("aside").getByRole("button", { name: "Status", exact: true }).click();
      await page.screenshot({ path: path.join(captureDir, "prod-offline-status-light-1050.png"), fullPage: true });
    }
  });
});
