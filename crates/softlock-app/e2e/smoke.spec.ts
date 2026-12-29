import fs from "node:fs";
import path from "node:path";
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Browser } from "@playwright/test";
import devServer from "../dev-server.json" with { type: "json" };
import platform from "../src/strings/platform.json" with { type: "json" };
import product from "../src/strings/product-name.json" with { type: "json" };

const origin = `http://${devServer.host}:${devServer.port}`;

test("window title comes from the product name", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveTitle(product.productName);
  await expect(page.locator("main")).toHaveAttribute("data-ipc-bridge", "fake");
  await expect(page.locator("main")).toHaveAttribute("data-platform-support", "ready");
  await expect(page.locator(".platform-status")).toHaveCount(0);
  await expect(page.getByRole("status")).toHaveCount(1);
});

test("macOS shows the unsupported platform message", async ({ browser }) => {
  await expectUnsupported(browser);
});

test("Linux shows the unsupported platform message", async ({ browser }) => {
  await expectUnsupported(browser);
});

test("tray lock now and the app button record tray and app sources", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("tray-lock").click();
  await expect(page.locator("main")).toHaveAttribute("data-lock-source", "Tray");
  await expect(page.getByTestId("lock")).toBeDisabled();
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Unlocked"));
  await page.getByTestId("lock").click();
  await expect(page.locator("main")).toHaveAttribute("data-lock-source", "App");
  await expect(page.locator("main")).toHaveAttribute("data-sources", "Tray,App");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "on");
});

test("subscribe shows locked and returns to unlocked after the pin stream", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("status-line")).toContainText("is off");
  await expect(page.getByTestId("tray-status")).toContainText("is off");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));
  await expect(page.getByTestId("status-line")).toContainText("coverage unverified");
  await expect(page.getByTestId("tray-status")).toContainText("coverage unverified");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "on");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Unlocked"));
  await expect(page.getByTestId("status-line")).toContainText("is off");
  await expect(page.getByTestId("tray-status")).toContainText("is off");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "off");
});

test("a pipe error does not show the unlocked state", async ({ page }) => {
  await page.goto("/");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Unlocked"));
  await page.evaluate(() => window.__SOFTLOCK_FAIL_PIPE__?.());
  await expect(page.getByTestId("status-line")).toHaveText("Protection unknown");
  await expect(page.getByTestId("service-line")).toHaveText("Service unavailable");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "unknown");
  await expect(page.getByTestId("lock")).toBeDisabled();
});

test("settings rejects a too-short pin and sets a long enough pin", async ({ page }) => {
  await page.goto("/");
  await go(page, "Unlock methods");
  await page.getByTestId("pin").fill("abc");
  await page.getByTestId("set-pin").click();
  await expect(page.getByTestId("pin-error")).toHaveText("PIN is too short");
  await expect(page.locator("main")).toHaveAttribute("data-set-pin", "0");
  await page.getByTestId("pin").fill("1357");
  await page.getByTestId("set-pin").click();
  await expect(page.getByTestId("pin-error")).toHaveCount(0);
  await expect(page.locator("main")).toHaveAttribute("data-set-pin", "1");
});

test("a missing hotkey is shown in the window", async ({ page }) => {
  await page.goto("/");
  await page.evaluate(() => window.__SOFTLOCK_SET_NOTICE__?.("hotkey unavailable"));
  await expect(page.getByTestId("hotkey-notice")).toHaveText("hotkey unavailable");
  await expect(page.locator("main")).toHaveAttribute("data-notice", "hotkey unavailable");
});

test("a pin that needs confirmation is not treated as a lock failure", async ({ page }) => {
  await page.goto("/");
  await go(page, "Unlock methods");
  await page.evaluate(() => {
    window.__SOFTLOCK_PIN_RESULT__ = "needs-confirmation";
  });
  await page.getByTestId("pin").fill("1357");
  await page.getByTestId("set-pin").click();
  await expect(page.getByTestId("pin-error")).toHaveText("Confirmation needed");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "off");
  await expect(page.locator("main")).toHaveAttribute("data-set-pin", "0");
  await expect(page.getByTestId("service-line")).toHaveText("Service running");
});

test("lock for real is a separate tray action", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("tray-hard-lock").click();
  await expect(page.locator("main")).toHaveAttribute("data-hard-lock", "1");
  await expect(page.locator("main")).toHaveAttribute("data-lock-source", "");
  await expect(page.getByTestId("tray-hard-lock")).toHaveText("Default OS Lock");
});

test("a fall-back event shows the local time and the reason after sign-in", async ({ page }) => {
  await page.goto("/");
  const atUtcMs = Date.UTC(2026, 10, 20, 12, 0, 0);
  await page.evaluate(
    (atUtcMs) => window.__SOFTLOCK_FALLBACK__?.(atUtcMs, "the lock host stopped answering"),
    atUtcMs,
  );
  const shown = await page.getByTestId("hotkey-notice").innerText();
  const local = new Date(atUtcMs);
  const pad = (value: number) => String(value).padStart(2, "0");
  const clock = `${local.getFullYear()}-${pad(local.getMonth() + 1)}-${pad(local.getDate())} ${pad(local.getHours())}:${pad(local.getMinutes())}:${pad(local.getSeconds())}`;
  expect(shown).toContain(`switched to the Windows lock at ${clock} because the lock host stopped answering`);
  expect(shown).not.toContain("1500 ms");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "off");
});

test("quitting the app does not stop the service", async ({ page }) => {
  await page.goto("/");
  await page.getByTestId("tray-quit").click();
  await expect(page.locator("main")).toHaveAttribute("data-quit", "local");
  await expect(page.locator("main")).toHaveAttribute("data-service-stop", "false");
  await expect(page.getByTestId("service-line")).toHaveText("Service running");
});

test("an invalid edit shows the field error and keeps editing closed while locked", async ({
  page,
}) => {
  await page.goto("/");
  await page.evaluate(() => window.__SOFTLOCK_CONFIG_ERRORS__?.("lock.hotkey: unsupported chord"));
  await expect(page.getByTestId("config-errors")).toHaveText("lock.hotkey: unsupported chord");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));
  await expect(page.locator("main")).toHaveAttribute("data-editing", "off");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "on");
});

test("a file edit made while locked waits for the apply prompt", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-config-hotkey", "Ctrl+Alt+Shift+L");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));
  await page.evaluate(() =>
    window.__SOFTLOCK_CONFIG_DISK__?.('hotkey = "Ctrl+Alt+Shift+K"\n'),
  );
  await expect(page.locator("main")).toHaveAttribute("data-config-hotkey", "Ctrl+Alt+Shift+L");
  await expect(page.locator("main")).toHaveAttribute("data-config-result", "");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Unlocked"));
  await expect(page.getByTestId("config-offer")).toHaveText(
    "Apply changes made to the config file?",
  );
  await expect(page.locator("main")).toHaveAttribute("data-config-offer", "pending");
  await expect(page.locator("main")).toHaveAttribute("data-config-hotkey", "Ctrl+Alt+Shift+L");
  await page.getByTestId("accept-config").click();
  await expect(page.locator("main")).toHaveAttribute("data-config-result", "Applied");
  await expect(page.locator("main")).toHaveAttribute("data-config-offer", "none");
  await expect(page.locator("main")).toHaveAttribute("data-config-hotkey", "Ctrl+Alt+Shift+K");
  await expect(page.locator("main")).toHaveAttribute("data-editing", "on");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "off");
});

test("declining a locked file edit keeps the previous hotkey", async ({ page }) => {
  await page.goto("/");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));
  await page.evaluate(() =>
    window.__SOFTLOCK_CONFIG_DISK__?.('hotkey = "Ctrl+Alt+Shift+K"\n'),
  );
  await expect(page.locator("main")).toHaveAttribute("data-config-hotkey", "Ctrl+Alt+Shift+L");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Unlocked"));
  await expect(page.getByTestId("config-offer")).toBeVisible();
  await page.getByTestId("decline-config").click();
  await expect(page.locator("main")).toHaveAttribute("data-config-result", "Kept");
  await expect(page.locator("main")).toHaveAttribute("data-config-offer", "none");
  await expect(page.locator("main")).toHaveAttribute("data-config-hotkey", "Ctrl+Alt+Shift+L");
});

const go = (page: import("@playwright/test").Page, route: string) =>
  page.locator("aside").getByRole("button", { name: route, exact: true }).click();

test("about the background service page matches the installer transparency RTF", async ({
  page,
}) => {
  await page.goto("/");
  await go(page, "About service");
  const about = page.getByTestId("about-service");
  await expect(about).toBeVisible();
  const rendered = normalizeText(await about.innerText());

  const rtfPath = path.resolve(
    import.meta.dirname,
    "../../../installer/windows/service-transparency.rtf",
  );
  const rtf = fs.readFileSync(rtfPath, "utf8");
  const installerText = normalizeText(rtfToPlainText(rtf));

  expect(rendered).toBe(installerText);
});

test("updater prompt shows release notes, supports channel switching, and requires downgrade confirmation", async ({
  page,
}) => {
  await page.goto("/");
  await page.evaluate(() => {
    window.__SOFTLOCK_UPDATE_FEED__ = {
      stable: { version: "0.2.0", notes: "Signed stable release notes" },
      dev: { version: "0.0.9-dev.1", notes: "Older dev build notes", isDowngrade: true },
    };
  });

  await expect(page.locator("main")).toHaveAttribute("data-update-channel", "stable");
  await go(page, "Updates");
  await page.getByTestId("check-updates").click();
  await expect(page.getByTestId("update-prompt")).toBeVisible();
  await expect(page.getByTestId("update-heading")).toHaveText("Update available");
  await expect(page.getByTestId("update-version")).toHaveText("0.2.0");
  await expect(page.getByTestId("update-notes")).toHaveText("Signed stable release notes");
  await page.getByTestId("install-update").click();
  await expect(page.getByTestId("update-status")).toHaveText("Installing update");

  await page.getByTestId("update-channel").selectOption("dev");
  await expect(page.locator("main")).toHaveAttribute("data-update-channel", "dev");
  await page.getByTestId("check-updates").click();
  await expect(page.getByTestId("update-version")).toHaveText("0.0.9-dev.1");
  await expect(page.getByTestId("update-notes")).toHaveText("Older dev build notes");
  await expect(page.getByTestId("install-update")).toBeDisabled();
  await page.getByTestId("confirm-downgrade").check();
  await expect(page.getByTestId("install-update")).toBeEnabled();
  await page.getByTestId("install-update").click();
  await expect(page.getByTestId("update-status")).toHaveText("Installing update");

  await page.getByTestId("update-auto-check").uncheck();
  await expect(page.locator("main")).toHaveAttribute("data-update-auto-check", "off");

  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));
  await expect(page.getByTestId("update-channel")).toBeDisabled();
  await expect(page.getByTestId("update-auto-check")).toBeDisabled();
  await expect(page.getByTestId("check-updates")).toBeDisabled();
});

test("status page shows service version and last self-check from GetStatus", async ({ page }) => {
  await page.goto("/");
  const checkedAt = Date.UTC(2026, 10, 21, 9, 30, 15);
  await page.evaluate(
    (ts) =>
      window.__SOFTLOCK_STATUS__?.({
        serviceVersion: "0.2.5",
        lastSelfCheckUtcMs: ts,
      }),
    checkedAt,
  );
  await expect(page.getByTestId("service-version")).toHaveText("0.2.5");
  await expect(page.locator("main")).toHaveAttribute("data-service-version", "0.2.5");
  const local = new Date(checkedAt);
  const pad = (value: number) => String(value).padStart(2, "0");
  const expected = `${local.getFullYear()}-${pad(local.getMonth() + 1)}-${pad(local.getDate())} ${pad(local.getHours())}:${pad(local.getMinutes())}:${pad(local.getSeconds())}`;
  await expect(page.getByTestId("last-self-check")).toHaveText(expected);
});

test("all settings controls are disabled with an explanation while locked", async ({ page }) => {
  await page.goto("/");
  await go(page, "Lock screen");
  await page.getByTestId("display-dimmed").check();
  await page.getByRole("button", { name: "Save Changes", exact: true }).click();
  await go(page, "Hardening");
  await page.getByTestId("hardening-summary").click();
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));

  await expect(page.getByTestId("locked-banner")).toBeVisible();
  await expect(page.getByTestId("locked-banner")).toContainText("disabled while the computer is locked");

  const routeControls: Array<[string, string[]]> = [
    ["Unlock methods", ["pin", "set-pin"]],
    [
      "Lock screen",
      [
        "display-opaque",
        "display-dimmed",
        "display-transparent",
        "dim-percent",
        "lock-message",
        "show-clock",
        "lock-hotkey",
        "preview-lock-screen",
        "save-settings",
      ],
    ],
    [
      "Keep awake & online",
      ["keep-awake-enabled", "keep-display-on", "battery-floor", "heat-check", "keep-online", "notify-on-drop"],
    ],
    [
      "Hardening",
      [
        "harden-touch-pen",
        "harden-gamepads",
        "harden-uac",
        "harden-notifications",
        "harden-accessibility",
        "harden-power-button",
      ],
    ],
    ["Updates", ["update-channel", "update-auto-check", "check-updates"]],
  ];
  for (const [route, ids] of routeControls) {
    await go(page, route);
    for (const id of ids) {
      await expect(page.getByTestId(id), `expected ${id} to be disabled while locked`).toBeDisabled();
    }
  }
});

test("display mode, live preview, battery floor, heat check, and hardening settings round-trip", async ({
  page,
}) => {
  await page.goto("/");
  await go(page, "Keep awake & online");

  await expect(page.getByTestId("heat-sources")).toContainText(
    "This computer doesn't report its temperature.",
  );
  await page.evaluate(() =>
    window.__SOFTLOCK_STATUS__?.({
      thermalSources: ["CPU Package (ACPI)", "Battery Thermal Zone"],
      powerFallbackNotice: "Switched to Windows lock because battery reached 15%",
    }),
  );
  await expect(page.getByTestId("heat-sources")).toContainText("CPU Package (ACPI)");
  await expect(page.getByTestId("heat-sources")).toContainText("Battery Thermal Zone");
  await expect(page.getByTestId("power-fallback-notice")).toContainText("battery reached 15%");

  await go(page, "Lock screen");
  await page.getByTestId("display-dimmed").check();
  await expect(page.getByTestId("dim-percent")).toBeEnabled();
  await page.getByTestId("dim-percent").fill("65");
  await expect(page.getByTestId("dim-percent-value")).toHaveText("65%");
  await page.getByTestId("lock-message").fill("Agent build running");
  await expect(page.getByTestId("preview-message")).toHaveText("Agent build running");
  await page.getByTestId("show-clock").uncheck();
  await expect(page.getByTestId("preview-clock")).toHaveCount(0);

  await page.getByTestId("preview-lock-screen").click();
  await expect(page.locator("main")).toHaveAttribute("data-preview-count", "1");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "off");
  await page.getByRole("button", { name: "Save Changes", exact: true }).click();
  await expect(page.getByTestId("settings-saved")).toBeVisible();

  await go(page, "Keep awake & online");
  await page.getByTestId("battery-floor").fill("25");
  await expect(page.getByTestId("battery-floor-value")).toHaveText("25%");
  await page.getByTestId("heat-check").selectOption("off");
  await page.getByRole("button", { name: "Save Changes", exact: true }).click();
  await expect(page.getByTestId("settings-saved")).toBeVisible();

  await go(page, "Hardening");
  await page.getByTestId("hardening-summary").click();
  await page.getByTestId("harden-power-button").selectOption("default");
  await page.getByRole("button", { name: "Save Changes", exact: true }).click();
  await expect(page.getByTestId("confirm-sensitive-card")).toBeVisible();
  await page.getByTestId("confirm-sensitive-approve").click();
  await expect(page.getByTestId("settings-saved")).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-display-mode", "dimmed");
  await expect(page.locator("main")).toHaveAttribute("data-dim-percent", "65");
  await expect(page.locator("main")).toHaveAttribute("data-show-clock", "off");
  await expect(page.locator("main")).toHaveAttribute("data-battery-floor", "25");
  await expect(page.locator("main")).toHaveAttribute("data-heat-check", "off");
});

test("every screen passes WCAG 2.2 AA accessibility scan in light, dark, and locked states", async ({
  page,
}) => {
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    await page.goto("/");
    await go(page, "Hardening");
    await page.getByTestId("hardening-summary").click();

    const unlockedScan = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
      .analyze();
    expect(
      unlockedScan.violations,
      `axe violations in ${colorScheme} unlocked mode: ${JSON.stringify(unlockedScan.violations, null, 2)}`,
    ).toEqual([]);

    await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Locked"));
    const lockedScan = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
      .analyze();
    expect(
      lockedScan.violations,
      `axe violations in ${colorScheme} locked mode: ${JSON.stringify(lockedScan.violations, null, 2)}`,
    ).toEqual([]);
  }
});

test("settings app is navigable and operable using keyboard only", async ({ page }) => {
  await page.goto("/");

  // First Tab lands on skip link, Enter moves focus to main landmark
  await page.keyboard.press("Tab");
  await expect(page.locator(".sl-skip")).toBeFocused();
  await page.keyboard.press("Enter");

  // Radio group navigation with ArrowDown switches Opaque -> Dimmed -> See-through
  await go(page, "Lock screen");
  await page.getByTestId("display-opaque").focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByTestId("display-dimmed")).toBeChecked();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByTestId("display-transparent")).toBeChecked();

  // Toggle show-clock checkbox with Space
  await page.getByTestId("show-clock").focus();
  await page.keyboard.press("Space");
  await expect(page.getByTestId("show-clock")).not.toBeChecked();

  // Trigger Preview with Enter without locking, then save Lock screen changes before switching tabs
  await page.getByTestId("preview-lock-screen").focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("main")).toHaveAttribute("data-preview-count", "1");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "off");
  await page.getByTestId("save-settings").focus();
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("settings-saved")).toBeVisible();

  // Open Hardening disclosure with Enter and toggle a switch with Space
  await go(page, "Hardening");
  await page.getByTestId("hardening-summary").focus();
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("hardening-disclosure")).toHaveAttribute("open", "");
  await page.getByTestId("harden-touch-pen").focus();
  await page.keyboard.press("Space");
  await expect(page.getByTestId("harden-touch-pen")).not.toBeChecked();

  // Save settings with Enter via DraftBar -> hardening change asks for confirmation -> approve with Enter
  await page.getByRole("button", { name: "Save Changes", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("confirm-sensitive-card")).toBeVisible();
  await page.getByTestId("confirm-sensitive-approve").focus();
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("settings-saved")).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-display-mode", "transparent");
  await expect(page.locator("main")).toHaveAttribute("data-show-clock", "off");
});

test("unlock methods screen reorders methods, refuses removing the last method, and shows confirmation step", async ({
  page,
}) => {
  await page.goto("/");
  await go(page, "Unlock methods");

  // Default: only Windows Hello is enabled. Trying to uncheck the last method shows a field error.
  await expect(page.locator("main")).toHaveAttribute("data-unlock-methods", "windows_hello");
  await page.getByTestId("unlock-toggle-windows_hello").click();
  await expect(page.getByTestId("unlock-field-error")).toBeVisible();
  await expect(page.getByTestId("unlock-toggle-windows_hello")).toBeChecked();

  // Enable Windows account password and move it above Windows Hello.
  await page.getByTestId("unlock-toggle-os_password").check();
  await page.getByTestId("unlock-up-os_password").click();
  await page.getByTestId("save-unlock-methods").click();

  // Confirmation step appears; live config has not changed yet.
  await expect(page.getByTestId("confirm-sensitive-card")).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-confirm-pending", "yes");
  await expect(page.locator("main")).toHaveAttribute("data-unlock-methods", "windows_hello");

  // Accessibility check while confirmation card is visible.
  const axeResults = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(axeResults.violations).toEqual([]);

  // Cancelling leaves the unlock methods unchanged.
  await page.getByTestId("confirm-sensitive-cancel").click();
  await expect(page.getByTestId("confirm-error")).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-unlock-methods", "windows_hello");

  // Reorder again and confirm -> applies the new order.
  await page.getByTestId("unlock-toggle-os_password").check();
  await page.getByTestId("unlock-up-os_password").click();
  await page.getByTestId("save-unlock-methods").click();
  await expect(page.getByTestId("confirm-sensitive-card")).toBeVisible();
  await page.getByTestId("confirm-sensitive-approve").click();
  await expect(page.getByTestId("settings-saved")).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute(
    "data-unlock-methods",
    "os_password,windows_hello",
  );
});

test("pause picker defaults to Efficiency, shows Suspend warning, shows unpausable reason, and renders post-unlock pause summary", async ({
  page,
}) => {
  await page.goto("/");
  await go(page, "Pause apps");

  // Off by default; suggested apps are not added until ticked; Teams shows unpausable reason.
  await expect(page.locator("main")).toHaveAttribute("data-pause-enabled", "off");
  await expect(page.locator("main")).toHaveAttribute("data-pause-count", "0");
  await expect(page.getByTestId("pause-unpausable-teams")).toContainText(
    "call, recording, or remote-control app",
  );

  // Enable pause, tick Chat App -> defaults to Efficiency (no Suspend warning yet).
  await page.getByTestId("pause-enabled").check();
  await page.getByTestId("pause-toggle-chat-app").check();
  await expect(page.getByTestId("pause-mode-chat-app")).toHaveValue("efficiency");
  await expect(page.getByTestId("pause-suspend-warning")).toHaveCount(0);

  // Switching to Suspend shows the strong-mode freeze warning before saving.
  await page.getByTestId("pause-mode-chat-app").selectOption("suspend");
  await expect(page.getByTestId("pause-suspend-warning")).toBeVisible();
  await expect(page.getByTestId("pause-suspend-warning")).toContainText("fully freezes");

  // Save pause settings (does not require sensitive-change confirmation).
  await page.getByTestId("save-pause-settings").click();
  await expect(page.getByTestId("settings-saved")).toBeVisible();
  await expect(page.locator("main")).toHaveAttribute("data-pause-enabled", "on");
  await expect(page.locator("main")).toHaveAttribute("data-pause-count", "1");

  // Post-unlock pause summary and power fallback notice render cleanly and pass axe.
  await page.evaluate(() => {
    window.__SOFTLOCK_PAUSE_SUMMARY__?.({
      paused: ["C:\\Apps\\Chat\\chat.exe"],
      skipped: [{ path: "C:\\Apps\\Teams\\ms-teams.exe", reason: "call, recording, or remote-control app" }],
      resumeFailures: [],
    });
    window.__SOFTLOCK_STATUS__?.({
      powerFallbackNotice: "Switched to Windows lock because battery reached 15%.",
    });
  });
  await expect(page.getByTestId("pause-summary-paused")).toContainText("chat.exe");
  await expect(page.getByTestId("pause-summary-skipped")).toContainText("ms-teams.exe");
  await expect(page.getByTestId("power-fallback-notice")).toContainText("15%");

  const axeResults = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(axeResults.violations).toEqual([]);
});

test("first-run wizard walks all 10 steps, enforces fail-closed checkbox, checks encryption, and applies config", async ({
  page,
}) => {
  await page.goto("/?wizard=1");
  await expect(page.getByTestId("setup-wizard")).toBeVisible();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 1 of 10");

  // Locking is refused before the fail-closed checkbox is accepted.
  await page.getByTestId("lock").click();
  await expect(page.locator("main")).toHaveAttribute("data-locked", "off");
  await expect(page.getByTestId("wizard-lock-error")).toContainText("fail-closed");

  // Step 1 -> Step 2 (Background service & admin rights)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 2 of 10");

  // Step 2 -> Step 3 (Fail-closed disclosure)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 3 of 10");
  await expect(page.getByTestId("wizard-next")).toBeDisabled();
  await page.getByTestId("wizard-fail-closed-checkbox").check();
  await expect(page.getByTestId("wizard-next")).toBeEnabled();

  // Step 3 -> Step 4 (Unlock methods)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 4 of 10");
  await expect(page.getByTestId("wizard-hello-status")).toContainText("Windows Hello");
  await page.getByTestId("wizard-pin-input").fill("8472");
  await page.getByTestId("wizard-set-pin").click();
  await expect(page.getByTestId("wizard-pin-saved")).toBeVisible();

  // Step 4 -> Step 5 (Hotkey)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 5 of 10");
  await page.getByTestId("wizard-hotkey").fill("Ctrl+Alt+Shift+K");

  // Step 5 -> Step 6 (Display mode + live preview)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 6 of 10");
  await page.getByTestId("wizard-display-dimmed").check();
  await page.getByTestId("wizard-preview").click();
  await expect(page.locator("main")).toHaveAttribute("data-preview-count", "1");

  // Step 6 -> Step 7 (Keep awake, heat-check status, optional pause picker skipped)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 7 of 10");
  await expect(page.getByTestId("wizard-battery-floor")).toHaveValue("15");
  await page.getByTestId("wizard-battery-floor").fill("20");
  await expect(page.getByTestId("wizard-thermal-status")).toContainText(
    "doesn't report its temperature",
  );
  await expect(page.getByTestId("wizard-pause-enabled")).not.toBeChecked();

  // Step 7 -> Step 8 (Takeover options all start off)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 8 of 10");
  await expect(page.getByTestId("wizard-takeover-winl")).not.toBeChecked();
  await expect(page.getByTestId("wizard-takeover-idle")).not.toBeChecked();
  await expect(page.getByTestId("wizard-takeover-lid")).not.toBeChecked();

  // Step 8 -> Step 9 (Disk-encryption check: Off, On, Unknown)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 9 of 10");
  await page.evaluate(() => window.__SOFTLOCK_STATUS__?.({ diskEncryption: "off" }));
  await expect(page.getByTestId("wizard-encryption-status")).toContainText("recommend");
  await page.evaluate(() => window.__SOFTLOCK_STATUS__?.({ diskEncryption: "on" }));
  await expect(page.getByTestId("wizard-encryption-status")).toContainText("turned on");
  await page.evaluate(() => window.__SOFTLOCK_STATUS__?.({ diskEncryption: "unknown" }));
  await expect(page.getByTestId("wizard-encryption-status")).toContainText("could not be checked");

  // Step 9 -> Step 10 (Guided 10-second test lock)
  await page.getByTestId("wizard-next").click();
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 10 of 10");
  const axeStep10 = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(axeStep10.violations).toEqual([]);

  await page.getByTestId("wizard-test-lock").click();
  await expect(page.locator("main")).toHaveAttribute("data-locked", "on");
  await page.evaluate(() => window.__SOFTLOCK_PUSH_STATE__?.("Unlocked"));
  await expect(page.getByTestId("wizard-test-lock-status")).toContainText("completed");

  await page.getByTestId("wizard-finish").click();
  await expect(page.getByTestId("setup-wizard")).toHaveCount(0);
  await expect(page.locator("main")).toHaveAttribute("data-config-hotkey", "Ctrl+Alt+Shift+K");
  await expect(page.locator("main")).toHaveAttribute("data-display-mode", "dimmed");
  await expect(page.locator("main")).toHaveAttribute("data-battery-floor", "20");
  await expect(page.locator("main")).toHaveAttribute("data-pause-enabled", "off");
  await expect(page.locator("main")).toHaveAttribute("data-pause-count", "0");
  await expect(page.locator("main")).toHaveAttribute("data-fail-closed-ack", "yes");
});

test("wizard step 7 displays reported thermal sources and preselects efficiency in pause picker", async ({
  page,
}) => {
  await page.goto("/?wizard=1");
  await page.evaluate(() =>
    window.__SOFTLOCK_STATUS__?.({
      thermalSources: ["ACPI\\ThermalZone\\TZ00"],
      failClosedAcknowledged: true,
    }),
  );
  // Advance to step 7
  for (let i = 1; i < 7; i++) {
    if (i === 3) {
      await page.getByTestId("wizard-fail-closed-checkbox").check();
    }
    await page.getByTestId("wizard-next").click();
  }
  await expect(page.getByTestId("wizard-progress")).toHaveText("Step 7 of 10");
  await expect(page.getByTestId("wizard-thermal-status")).toContainText("ACPI\\ThermalZone\\TZ00");

  // Picking an app preselects efficiency mode
  await page.getByTestId("wizard-pause-app-chat-app").check();
  await expect(page.getByTestId("wizard-pause-mode-chat-app")).toHaveValue("efficiency");

  const axeStep7 = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(axeStep7.violations).toEqual([]);
});

test("export diagnostics button works from the App and passes accessibility scan", async ({
  page,
}) => {
  await page.goto("/");
  await page.getByTestId("export-diagnostics").click();
  await expect(page.getByTestId("diagnostics-status")).toContainText("softlock-diagnostics.zip");

  const axeResults = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(axeResults.violations).toEqual([]);
});

function rtfToPlainText(rtf: string): string {
  return rtf
    .replace(/\{\\fonttbl[^}]*\{[^}]*\}[^}]*\}/g, "")
    .replace(/\\par\b\s?/g, "\n")
    .replace(/\\u(-?\d+)\?/g, (_, code) => String.fromCharCode(Number(code)))
    .replace(/\\([\\{}])/g, "$1")
    .replace(/\\[a-z]+-?\d* ?/g, "")
    .replace(/[{}]/g, "")
    .replace(/^- /gm, "");
}

function normalizeText(text: string): string {
  return text.replace(/\s+/g, " ").trim();
}

async function expectUnsupported(browser: Browser) {
  const context = await browser.newContext({ baseURL: origin });
  await context.addInitScript((message) => {
    window.__SOFTLOCK_PLATFORM_STATUS__ = { supported: false, message };
  }, platform.unsupported);
  const page = await context.newPage();
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-platform-support", "unsupported");
  await expect(page.getByRole("status")).toHaveText(platform.unsupported);
  await context.close();
}
