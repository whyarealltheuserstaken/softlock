import fs from "node:fs";
import path from "node:path";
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
  await expect(page.getByRole("status")).toHaveCount(0);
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
  await expect(page.getByTestId("status-line")).toContainText("is on");
  await expect(page.getByTestId("tray-status")).toContainText("is on");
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
  await expect(page.getByTestId("status-line")).toContainText("is on");
  await expect(page.getByTestId("service-line")).toHaveText("Service not running");
  await expect(page.locator("main")).toHaveAttribute("data-locked", "on");
});

test("settings rejects a too-short pin and sets a long enough pin", async ({ page }) => {
  await page.goto("/");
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
  await expect(page.getByTestId("tray-hard-lock")).toHaveText("Lock for real");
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

test("about the background service page matches the installer transparency RTF", async ({
  page,
}) => {
  await page.goto("/");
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
