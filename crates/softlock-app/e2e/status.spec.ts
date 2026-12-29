import { expect, test } from "@playwright/test";


// Use the real app + Tauri adapter. Only change the Vite dev server's bridge selector.
test("real adapter rejects delayed snapshots and PIN display across reconnects", async ({ page }) => {
  await page.route("**/src/ipc/bridge.ts*", async route => {
    const response = await route.fetch();
    const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
    await route.fulfill({ response, body });
  });
  await page.addInitScript(() => {
    const w = window as any;
    const events = new Map();
    const callbacks: Function[] = [];
    w.push = (seq: number, state: string | null) =>
      callbacks[events.get("owner-view")]({ payload: {
        seq, state, locked: state !== "Unlocked",
        transport: state ? "connected" : "unavailable", service_running: !!state,
      } });
    w.__TAURI_INTERNALS__ = {
      transformCallback: (cb: Function) => callbacks.push(cb) - 1,
      invoke: async (command: string, args: any) => {
        switch (command) {
          case "plugin:event|listen":
            events.set(args.event, args.handler);
            return args.handler;
          case "platform_status": return {supported:true};
          case "owner_view":
            return new Promise(resolve => { w.initial = () => resolve({
              seq: 1, state: "Unlocked", locked:false, service_running:true, transport:"connected",
            }); });
          case "get_settings": return (await import("/src/ipc/bridge.ts")).defaultSettings();
          case "reveal_pin": return new Promise(resolve => { w.complete = () => resolve("synthetic"); });
          default: throw Error("unavailable");
        }
      },
    };
  });
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-ipc-bridge", "tauri");
  await page.waitForFunction(() => !!(window as any).initial);
  const status = page.getByTestId("status-line");
  await expect(status).toHaveText("Checking protection…");
  await page.evaluate(() => {
    const w = window as any;
    w.push(2, null);
    w.initial();
  });
  await expect(status).toHaveText("Protection unknown");
  await expect(page.getByTestId("lock")).toBeDisabled();
  await expect(page.getByTestId("autostart-toggle")).toBeDisabled();
  await expect(page.getByTestId("service-version")).toHaveText("Unavailable");
  await expect(page.getByText("Chat App")).toHaveCount(0);
  await page.evaluate(() => (window as any).push(3, "Unlocked"));
  await page.locator("aside").getByRole("button", { name: "Unlock methods", exact: true }).click();
  const reveal = page.getByTestId("view-pin");
  await reveal.click();
  await page.waitForFunction(() => !!(window as any).complete);
  await page.evaluate(() => {
    const w = window as any;
    w.leaked = false;
    new MutationObserver(records => {
      for (const record of records) for (const node of record.addedNodes) {
        if (node.textContent?.includes("synthetic")) w.leaked = true;
      }
    }).observe(document.body,{subtree:true, childList:true});
    w.push(4, "Locked");
    for (let i=5; i<45; i+=2) {
      w.push(i, null);
      w.push(i+1, "Unlocked");
    }
    w.complete();
    w.push(4, "Locked");
  });
  await expect(reveal).toBeEnabled();
  await expect(status).toContainText("is off");
  await expect(page.getByTestId("revealed-pin")).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).leaked)).toBe(false);

  const request = async () => {
    await page.evaluate(() => { delete (window as any).complete; });
    await reveal.dblclick();
    await page.waitForFunction(() => !!(window as any).complete);
  };
  const complete = () => page.evaluate(() => (window as any).complete());
  await request();
  await page.keyboard.press("Escape");
  await complete();
  await expect(page.getByTestId("revealed-pin")).toHaveCount(0);
  await request();
  await page.evaluate(() => window.dispatchEvent(new Event("pagehide")));
  await complete();
  await expect(page.getByTestId("revealed-pin")).toHaveCount(0);
  await page.clock.install();
  await request();
  await complete();
  const value = page.getByTestId("revealed-pin");
  await expect(value).toBeVisible();
  await expect(value).not.toHaveAttribute("role", "status");
  await page.clock.fastForward(15001);
  await expect(value).toHaveCount(0);
  await request();
  await complete();
  await expect(value).toBeVisible();
  await reveal.click();
  await expect(value).toHaveCount(0);
});
