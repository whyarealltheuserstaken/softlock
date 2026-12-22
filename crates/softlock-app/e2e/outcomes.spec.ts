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
    await page.locator("aside").getByRole("button", {name: "Status", exact: true}).click();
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
    await page.locator("aside").getByRole("button", {name: "Status", exact: true}).click();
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
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").uncheck();
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("update-auto-check").uncheck();
    await expect(page.locator("main")).toHaveAttribute("data-update-auto-check", "off");
    await page.getByTestId("update-channel").selectOption("dev");
    await expect(page.locator("main")).toHaveAttribute("data-update-channel", "dev");

    // Unrelated dirty draft edit (show-clock unchecked) must still be preserved!
    await expect(page.getByTestId("show-clock")).not.toBeChecked();

    await page.locator("aside").getByRole("button", { name: "Lock screen", exact: true }).click();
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

  test("D-40 & D-13: edit while pending, out-of-order saves, and overlapping update preference", async ({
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
      const w = window as unknown as Record<string, unknown>;
      w.__REPLIES__ = [] as Array<() => void>;
      w.__SAVED__ = null;
      w.__TAURI_INTERNALS__ = {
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
            case "save_settings":
              w.__SAVED__ = args?.settings;
              return new Promise((resolve) => {
                (w.__REPLIES__ as Array<() => void>).push(() =>
                  resolve({ applied: true, settings: args?.settings, errors: [] }),
                );
              });
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");

    // 1. Edit while save pending -> newer edit (clock=true) MUST be preserved when older save resolves.
    const clock = page.getByTestId("show-clock");
    const save = page.getByTestId("save-settings");
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await clock.uncheck();
    await save.click();
    await page.waitForFunction(() => (window as unknown as { __REPLIES__: unknown[] }).__REPLIES__.length === 1);
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await clock.check();
    await expect(clock).toBeChecked();
    await page.evaluate(() => (window as unknown as { __REPLIES__: Array<() => void> }).__REPLIES__[0]());
    await page.waitForTimeout(100);
    await expect(clock).toBeChecked();
    await expect(page.getByTestId("settings-saved")).toBeHidden();

    // 2. Overlapping update preference off during earlier save -> queued cleanly behind save, no deadlock, preference stays false and next save sends false.
    await page.reload();
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await clock.uncheck();
    await save.click();
    await page.waitForFunction(() => (window as unknown as { __REPLIES__: unknown[] }).__REPLIES__.length === 1);
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("update-auto-check").uncheck();
    // Resolve the first save -> queued set_update_auto_check runs immediately after without deadlock.
    await page.evaluate(() => (window as unknown as { __REPLIES__: Array<() => void> }).__REPLIES__[0]());
    await expect(page.locator("main")).toHaveAttribute("data-update-auto-check", "off");
    await expect(page.getByTestId("update-auto-check")).not.toBeChecked();
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await clock.check();
    await save.click();
    await page.waitForFunction(() => (window as unknown as { __REPLIES__: unknown[] }).__REPLIES__.length === 2);
    const sentAutoCheck = await page.evaluate(
      () => (window as unknown as { __SAVED__: { updates: { auto_check: boolean } } }).__SAVED__.updates.auto_check,
    );
    expect(sentAutoCheck).toBe(false);

    // 3. Two overlapping saves are serialized in FIFO order without deadlock; newer edit while queued is preserved.
    await page.reload();
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await clock.uncheck();
    await save.click();
    await page.waitForFunction(() => (window as unknown as { __REPLIES__: unknown[] }).__REPLIES__.length === 1);
    await save.click();
    // Second save waits until first save completes (serialized queue).
    await page.evaluate(() => (window as unknown as { __REPLIES__: Array<() => void> }).__REPLIES__[0]());
    await page.waitForFunction(() => (window as unknown as { __REPLIES__: unknown[] }).__REPLIES__.length === 2);
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await clock.check();
    await expect(clock).toBeChecked();
    await page.evaluate(() => (window as unknown as { __REPLIES__: Array<() => void> }).__REPLIES__[1]());
    await page.waitForTimeout(100);
    await expect(clock).toBeChecked();
    await expect(page.getByTestId("settings-saved")).toBeHidden();
  });

  test("D-41: rejected save echoing submitted values never mutates effective settings", async ({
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
            case "save_settings":
              return {
                applied: false,
                settings: args?.settings,
                errors: ["service refused save"],
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");

    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").uncheck();
    await page.getByTestId("save-settings").click();
    await expect(page.getByTestId("config-errors")).toContainText("service refused save");

    // Newly opened wizard MUST reflect authoritative effective show_clock=true, NOT rejected false.
    await page.locator("aside").getByRole("button", {name: "Status", exact: true}).click();
    await page.getByTestId("open-wizard").click();
    for (let k = 1; k < 6; k++) {
      if (k === 3) await page.getByTestId("wizard-fail-closed-checkbox").check();
      await page.getByTestId("wizard-next").click();
    }
    await expect(page.getByTestId("wizard-show-clock")).toBeChecked();
  });

  test("D-42: wizard disables Back/PIN input while pending and invalidates prior PIN success on new input", async ({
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
      const w = window as unknown as Record<string, unknown>;
      w.__FINISH_PIN__ = null;
      w.__FINISH_SAVE__ = null;
      w.__TAURI_INTERNALS__ = {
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
              return new Promise((resolve) => {
                w.__FINISH_PIN__ = () => resolve({ accepted: true, field_error: null });
              });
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
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await page.locator("aside").getByRole("button", {name: "Status", exact: true}).click();
    await page.getByTestId("open-wizard").click();
    for (let k = 1; k < 4; k++) {
      if (k === 3) await page.getByTestId("wizard-fail-closed-checkbox").check();
      await page.getByTestId("wizard-next").click();
    }

    // Pending PIN: input and Back MUST be disabled while in-flight.
    await page.getByTestId("wizard-pin-input").fill("135790");
    await page.getByTestId("wizard-set-pin").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __FINISH_PIN__: unknown }).__FINISH_PIN__));
    await expect(page.getByTestId("wizard-pin-input")).toBeDisabled();
    await expect(page.getByTestId("wizard-back")).toBeDisabled();

    await page.evaluate(() => (window as unknown as { __FINISH_PIN__: () => void }).__FINISH_PIN__());
    await expect(page.getByTestId("wizard-pin-saved")).toBeVisible();
    await expect(page.getByTestId("wizard-pin-input")).toBeEnabled();

    // Typing replacement PIN clears prior saved notice.
    await page.getByTestId("wizard-pin-input").fill("246810");
    await expect(page.getByTestId("wizard-pin-saved")).toBeHidden();

    // Advance to Step 10 -> pending Finish disables Back; resolving closes wizard cleanly.
    for (let k = 4; k < 10; k++) {
      await page.getByTestId("wizard-next").click();
    }
    await page.getByTestId("wizard-finish").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __FINISH_SAVE__: unknown }).__FINISH_SAVE__));
    await expect(page.getByTestId("wizard-back")).toBeDisabled();
    await page.evaluate(() => (window as unknown as { __FINISH_SAVE__: () => void }).__FINISH_SAVE__());
    await expect(page.getByTestId("setup-wizard")).toHaveCount(0);
  });

  test("D-51: external update preference returned in verified save syncs displayed checkbox and next payload", async ({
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
      const w = window as unknown as Record<string, unknown>;
      w.__SENT__ = [];
      let saveCall = 0;
      w.__TAURI_INTERNALS__ = {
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
            case "save_settings": {
              saveCall++;
              const submitted = structuredClone(args?.settings as typeof settings);
              (w.__SENT__ as boolean[]).push(submitted.updates.auto_check);
              if (saveCall === 1) {
                // External authority already changed auto_check to false; verified readback returns false.
                submitted.updates.auto_check = false;
                upd.auto_check = false;
              }
              return { applied: true, settings: submitted, errors: [] };
            }
            case "set_update_auto_check":
              return {
                ...upd,
                status: "error",
                error: "Update preferences changed concurrently; reload to verify",
              };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("update-auto-check")).toBeChecked();

    // First save returns verified readback with auto_check=false -> displayed checkbox MUST sync to false!
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").uncheck();
    await page.getByTestId("save-settings").click();
    await expect(page.getByTestId("settings-saved")).toBeVisible();
    await expect(page.getByTestId("update-auto-check")).not.toBeChecked();
    await expect(page.locator("main")).toHaveAttribute("data-update-auto-check", "off");

    // Next unrelated save MUST submit auto_check=false too.
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").check();
    await page.getByTestId("save-settings").click();
    await expect(page.getByTestId("settings-saved")).toBeVisible();
    const sent = await page.evaluate(() => (window as unknown as { __SENT__: boolean[] }).__SENT__);
    expect(sent).toEqual([true, false]);

    // Preference write returning explicit error MUST surface error without corrupting auto_check=false.
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("update-auto-check").click();
    await expect(page.getByTestId("update-status")).toContainText("changed concurrently");
    await expect(page.getByTestId("update-auto-check")).not.toBeChecked();
  });

  test("D-51: delayed update-state event does not overwrite committed update preference or next save payload", async ({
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
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__SENT__ = [];
      w.__EMIT_STALE_UPDATE__ = null;
      w.__COMMIT_PREF__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          switch (cmd) {
            case "plugin:event|listen":
              if (args?.event === "update-state") {
                const handler = args.handler as number;
                w.__EMIT_STALE_UPDATE__ = () =>
                  callbacks[handler]({
                    event: "update-state",
                    payload: { ...upd, auto_check: true, channel: "stable", status: "up_to_date" },
                  });
              }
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
              return new Promise((resolve) => {
                w.__COMMIT_PREF__ = () => {
                  upd.auto_check = false;
                  resolve({ ...upd });
                };
              });
            case "save_settings": {
              const submitted = structuredClone(args?.settings as typeof settings);
              (w.__SENT__ as boolean[]).push(submitted.updates.auto_check);
              return { applied: true, settings: submitted, errors: [] };
            }
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("update-auto-check")).toBeChecked();

    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("update-auto-check").uncheck();
    await page.waitForFunction(() => Boolean((window as unknown as { __COMMIT_PREF__: unknown }).__COMMIT_PREF__));
    await page.evaluate(() => (window as unknown as { __COMMIT_PREF__: () => void }).__COMMIT_PREF__());
    await expect(page.getByTestId("update-auto-check")).not.toBeChecked();

    // Delayed update-state telemetry event carrying stale auto_check=true MUST NOT overwrite UI or next save payload.
    await page.evaluate(() => (window as unknown as { __EMIT_STALE_UPDATE__: () => void }).__EMIT_STALE_UPDATE__());
    await expect(page.getByTestId("update-auto-check")).not.toBeChecked();
    await expect(page.locator("main")).toHaveAttribute("data-update-auto-check", "off");

    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").uncheck();
    await page.getByTestId("save-settings").click();
    await expect(page.getByTestId("settings-saved")).toBeVisible();
    const sent = await page.evaluate(() => (window as unknown as { __SENT__: boolean[] }).__SENT__);
    expect(sent).toEqual([false]);
  });

  test("D-51/D-13: queued update preference write is invalidated across Lock->Unlock session change", async ({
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
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__OPS__ = [];
      w.__PUSH_OWNER__ = null;
      w.__COMMIT_SAVE__ = null;
      w.__TAURI_INTERNALS__ = {
        transformCallback: (fn: (event: unknown) => void) => callbacks.push(fn) - 1,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
          (w.__OPS__ as string[]).push(cmd);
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
              return { ...dto, seq: ++seq };
            case "get_autostart":
              return true;
            case "update_state":
              return { ...upd };
            case "get_settings":
              return structuredClone(settings);
            case "save_settings":
              return new Promise((resolve) => {
                w.__COMMIT_SAVE__ = () =>
                  resolve({ applied: true, settings: args?.settings, errors: [] });
              });
            case "set_update_auto_check":
              return { ...upd, auto_check: false };
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");

    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").uncheck();
    await page.getByTestId("save-settings").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __COMMIT_SAVE__: unknown }).__COMMIT_SAVE__));

    // Queue an update preference change while save_settings is in flight, then cycle Lock -> Unlock.
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("update-auto-check").uncheck();
    await page.evaluate(() => {
      const w = window as unknown as {
        __PUSH_OWNER__: (v: Record<string, unknown>) => void;
        __COMMIT_SAVE__: () => void;
      };
      w.__PUSH_OWNER__({ locked: true, state: "Locked" });
      w.__PUSH_OWNER__({ locked: false, state: "Unlocked" });
      w.__COMMIT_SAVE__();
    });
    await page.waitForTimeout(300);

    const prefCalls = await page.evaluate(() =>
      (window as unknown as { __OPS__: string[] }).__OPS__.filter((c) => c === "set_update_auto_check").length,
    );
    expect(prefCalls).toBe(0);
    await expect(page.getByTestId("settings-saved")).toBeHidden();
  });

  test("D-51 (external9): accepting external config offer atomically syncs displayed update preferences and next save payload", async ({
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
      const callbacks: ((event: unknown) => void)[] = [];
      const w = window as unknown as Record<string, unknown>;
      w.__PUSH_OWNER__ = null;
      w.__SENT__ = [];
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
              return { ...upd };
            case "accept_config":
              settings.updates.auto_check = false;
              settings.updates.channel = "dev";
              return { ...dto, seq: ++seq, config_offer: false };
            case "get_settings":
              return structuredClone(settings);
            case "save_settings": {
              const submitted = structuredClone(args?.settings as typeof settings);
              (w.__SENT__ as Array<{ auto_check: boolean; channel: string }>).push({
                auto_check: submitted.updates.auto_check,
                channel: submitted.updates.channel,
              });
              return { applied: true, settings: submitted, errors: [] };
            }
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await expect(page.getByTestId("update-auto-check")).toBeChecked();
    await expect(page.getByTestId("update-channel")).toHaveValue("stable");

    await page.evaluate(() =>
      (window as unknown as { __PUSH_OWNER__: (v: Record<string, unknown>) => void }).__PUSH_OWNER__({
        config_offer: true,
      }),
    );
    await page.getByTestId("accept-config").click();

    await expect(page.getByTestId("update-auto-check")).not.toBeChecked();
    await expect(page.getByTestId("update-channel")).toHaveValue("dev");

    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").uncheck();
    await page.getByTestId("save-settings").click();
    await expect(page.getByTestId("settings-saved")).toBeVisible();
    const sent = await page.evaluate(
      () => (window as unknown as { __SENT__: Array<{ auto_check: boolean; channel: string }> }).__SENT__,
    );
    expect(sent).toEqual([{ auto_check: false, channel: "dev" }]);
  });

  test("D-51 (check9): concurrent check_updates never swallows preference receipt in either completion order", async ({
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
      const w = window as unknown as Record<string, unknown>;
      w.__SENT__ = [];
      w.__COMMIT_PREF__ = null;
      w.__COMMIT_CHECK__ = null;
      w.__PREF_REJECT__ = false;
      w.__TAURI_INTERNALS__ = {
        transformCallback: () => 0,
        invoke: async (cmd: string, args?: Record<string, unknown>) => {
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
              return { ...upd };
            case "get_settings":
              return structuredClone(settings);
            case "check_updates":
              return new Promise((resolve) => {
                w.__COMMIT_CHECK__ = () => resolve({ ...upd, auto_check: true, status: "up_to_date" });
              });
            case "set_update_auto_check":
              return new Promise((resolve) => {
                w.__COMMIT_PREF__ = () => {
                  if (w.__PREF_REJECT__) {
                    resolve({ ...upd, status: "error", error: "concurrent write conflict" });
                  } else {
                    upd.auto_check = false;
                    resolve({ ...upd, auto_check: false, status: "idle", error: null });
                  }
                };
              });
            case "save_settings": {
              const submitted = structuredClone(args?.settings as typeof settings);
              (w.__SENT__ as boolean[]).push(submitted.updates.auto_check);
              return { applied: true, settings: submitted, errors: [] };
            }
            default:
              throw new Error(`unexpected cmd: ${cmd}`);
          }
        },
      };
    }, DEFAULT_SETTINGS);

    // Order 1: check_updates resolves BEFORE set_update_auto_check succeeds -> receipt MUST NOT be swallowed.
    await page.goto("/");
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("update-auto-check").uncheck();
    await page.waitForFunction(() => Boolean((window as unknown as { __COMMIT_PREF__: unknown }).__COMMIT_PREF__));
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("check-updates").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __COMMIT_CHECK__: unknown }).__COMMIT_CHECK__));
    await page.evaluate(() => (window as unknown as { __COMMIT_CHECK__: () => void }).__COMMIT_CHECK__());
    await page.evaluate(() => (window as unknown as { __COMMIT_PREF__: () => void }).__COMMIT_PREF__());

    await expect(page.getByTestId("update-auto-check")).not.toBeChecked();
    await page.locator("aside").getByRole("button", {name: "Lock screen", exact: true}).click();
    await page.getByTestId("show-clock").uncheck();
    await page.getByTestId("save-settings").click();
    await expect(page.getByTestId("settings-saved")).toBeVisible();
    let sent = await page.evaluate(() => (window as unknown as { __SENT__: boolean[] }).__SENT__);
    expect(sent).toEqual([false]);

    // Order 2: reload, rejection path while check_updates overlaps -> error MUST surface and keep checkbox true.
    await page.reload();
    await expect(page.getByTestId("status-line")).toContainText("is off");
    await page.evaluate(() => {
      (window as unknown as { __PREF_REJECT__: boolean }).__PREF_REJECT__ = true;
    });
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("update-auto-check").uncheck();
    await page.waitForFunction(() => Boolean((window as unknown as { __COMMIT_PREF__: unknown }).__COMMIT_PREF__));
    await page.locator("aside").getByRole("button", {name: "Updates", exact: true}).click();
    await page.getByTestId("check-updates").click();
    await page.waitForFunction(() => Boolean((window as unknown as { __COMMIT_CHECK__: unknown }).__COMMIT_CHECK__));
    await page.evaluate(() => (window as unknown as { __COMMIT_CHECK__: () => void }).__COMMIT_CHECK__());
    await page.evaluate(() => (window as unknown as { __COMMIT_PREF__: () => void }).__COMMIT_PREF__());

    await expect(page.getByTestId("update-status")).toContainText("concurrent write conflict");
    await expect(page.getByTestId("update-auto-check")).toBeChecked();
  });
});
