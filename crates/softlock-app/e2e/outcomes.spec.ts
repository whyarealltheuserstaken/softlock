import { expect, test } from "@playwright/test";

const DEFAULT_SETTINGS = {
  schema_version: 1,
  lock: {
    hotkey: "Ctrl+Alt+Shift+L",
    message: "",
    show_clock: true,
    clock_24h: true,
    show_date: true,
    show_unlock_hint: true,
    display: "opaque",
    dim_percent: 50,
    background_color: "#0F1726",
    text_color: "#FFFFFF",
    text_opacity: 100,
  },
  unlock: {
    methods: ["windows_hello"],
    softlock_pin_enabled: false,
  },
  keep_awake: {
    enabled: true,
    keep_display_on: "auto",
    battery_floor_percent: 15,
    heat_check: "auto",
  },
  pause: {
    enabled: false,
    apps: [],
  },
  network: {
    keep_online: true,
    notify_on_drop: true,
  },
  takeover: {
    win_l: false,
    idle_lock: false,
    idle_minutes: 10,
    lid_close: false,
  },
  hardening: {
    disable_touch_pen: true,
    disable_game_controllers: true,
    uac_require_credentials: true,
    suppress_notifications: true,
    stop_accessibility_input: true,
    power_button: "do_nothing",
  },
  updates: {
    channel: "stable",
    auto_check: true,
  },
};

test.describe("SL-01B (D-8) and SL-02 (D-13) mocked Tauri adapter outcomes", () => {
  test("D-8: rejected wizard save stays open with draft; failed PIN clears prior success", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });
    await page.addInitScript((settings) => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: "0.1.11",
        last_self_check_utc_ms: 1797000000000,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: settings.lock.hotkey,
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
      let pinCalls = 0;
      (window as unknown as Record<string, unknown>).__TEST_SAVE_SHOULD_FAIL__ = true;
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        transformCallback: () => 0,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return { ...dto, seq: ++seq };
            case "get_autostart":
              return true;
            case "update_state":
              return upd;
            case "get_settings":
              return structuredClone(settings);
            case "set_pin":
              pinCalls++;
              if (pinCalls === 1) {
                return { accepted: true, field_error: null };
              }
              throw new Error("mock transport unavailable");
            case "save_settings":
              if ((window as unknown as Record<string, unknown>).__TEST_SAVE_SHOULD_FAIL__) {
                return {
                  applied: false,
                  settings,
                  errors: ["service refused save"],
                };
              }
              return {
                applied: true,
                settings: args?.settings ?? settings,
                errors: [],
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");

    // Open wizard -> Step 4: first PIN succeeds, second PIN fails and MUST clear earlier saved state.
    await page.getByTestId("open-wizard").click();
    await expect(page.getByTestId("setup-wizard")).toBeVisible();
    await page.getByTestId("wizard-next").click(); // step 2
    await page.getByTestId("wizard-next").click(); // step 3
    await page.getByTestId("wizard-fail-closed-checkbox").check();
    await page.getByTestId("wizard-next").click(); // step 4

    await page.getByTestId("wizard-pin-input").fill("135790");
    await page.getByTestId("wizard-set-pin").click();
    await expect(page.getByTestId("wizard-pin-saved")).toBeVisible();
    await expect(page.getByTestId("wizard-pin-input")).toHaveValue("");

    await page.getByTestId("wizard-pin-input").fill("246810");
    await page.getByTestId("wizard-set-pin").click();
    await expect(page.getByTestId("wizard-pin-saved")).toBeHidden();
    await expect(page.getByTestId("wizard-pin-error")).toBeVisible();
    await expect(page.getByTestId("wizard-pin-input")).toHaveValue("");

    // Reload fresh for Step 10 rejected vs accepted wizard save.
    await page.reload();
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await page.getByTestId("open-wizard").click();
    for (let step = 1; step < 10; step++) {
      if (step === 3) {
        await page.getByTestId("wizard-fail-closed-checkbox").check();
      }
      await page.getByTestId("wizard-next").click();
    }

    await page.getByTestId("wizard-finish").click();
    await expect(page.getByTestId("setup-wizard")).toBeVisible();
    await expect(page.getByTestId("wizard-save-error")).toContainText("service refused save");

    // Now allow save to succeed and retry Finish -> wizard closes cleanly.
    await page.evaluate(() => {
      (window as unknown as Record<string, unknown>).__TEST_SAVE_SHOULD_FAIL__ = false;
    });
    await page.getByTestId("wizard-finish").click();
    await expect(page.getByTestId("setup-wizard")).toHaveCount(0);
  });

  test("D-13: disabling auto-check and editing an unrelated clock option preserves auto_check=false", async ({
    page,
  }) => {
    await page.route("**/src/ipc/bridge.ts*", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("import.meta.env.VITE_IPC_BRIDGE", '"tauri"');
      await route.fulfill({ response, body });
    });
    await page.addInitScript((settings) => {
      let seq = 1;
      const dto = {
        seq,
        transport: "connected",
        service_running: true,
        locked: false,
        state: "Unlocked",
        lock_source: null,
        service_version: "0.1.11",
        last_self_check_utc_ms: 1797000000000,
        config_offer: false,
        config_errors: "",
        notice: "",
        config_hotkey: settings.lock.hotkey,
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
      const savedPayloads: unknown[] = [];
      (window as unknown as Record<string, unknown>).__SAVED_PAYLOADS__ = savedPayloads;
      (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
        transformCallback: () => 0,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              return 1;
            case "platform_status":
              return { supported: true, message: null };
            case "owner_view":
              return { ...dto, seq: ++seq };
            case "get_autostart":
              return true;
            case "update_state":
              return { ...upd };
            case "get_settings":
              return structuredClone(settings);
            case "set_update_auto_check":
              upd.auto_check = Boolean(args?.autoCheck);
              return { ...upd };
            case "set_update_channel":
              upd.channel = String(args?.channel ?? "stable");
              return { ...upd };
            case "save_settings":
              savedPayloads.push(args?.settings);
              return {
                applied: true,
                settings: args?.settings ?? settings,
                errors: [],
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");

    // First make an unrelated dirty edit (uncheck show-clock), then disable auto-check & switch channel.
    await page.getByTestId("show-clock").uncheck();
    await page.getByTestId("update-auto-check").uncheck();
    await expect(page.locator("main")).toHaveAttribute("data-update-auto-check", "off");
    await page.getByTestId("update-channel").selectOption("dev");
    await expect(page.locator("main")).toHaveAttribute("data-update-channel", "dev");

    // Unrelated dirty draft edit (show-clock unchecked) must still be preserved!
    await expect(page.getByTestId("show-clock")).not.toBeChecked();

    // Save settings -> submitted payload must carry BOTH auto_check=false, channel="dev", and show_clock=false.
    await page.getByTestId("save-settings").click();
    await expect(page.getByTestId("settings-saved")).toBeVisible();

    const payloads = await page.evaluate(
      () => (window as unknown as { __SAVED_PAYLOADS__: Array<{ lock: { show_clock: boolean }; updates: { auto_check: boolean; channel: string } }> }).__SAVED_PAYLOADS__,
    );
    expect(payloads).toHaveLength(1);
    expect(payloads[0].updates.auto_check).toBe(false);
    expect(payloads[0].updates.channel).toBe("dev");
    expect(payloads[0].lock.show_clock).toBe(false);
  });
});
