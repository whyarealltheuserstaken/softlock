<script lang="ts">
  import { onMount } from "svelte";
  import {
    cloneSettings,
    createIpcBridge,
    formatLocalClock,
    loadPlatformStatus,
    pinErrorText,
    serviceLine,
    statusLine,
    type HeatCheckMode,
    type OwnerView,
    type PowerButtonMode,
    type ScreenDisplayMode,
    type TriStateValue,
    type UpdateChannelName,
    type UserSettings,
  } from "./ipc/bridge";
  import product from "./strings/product-name.json";
  import ui from "./strings/ui.json";
  import { serviceTransparency } from "./strings/transparency";
  import AppShell from "./ui/AppShell.svelte";
  import Banner from "./ui/Banner.svelte";
  import DraftBar from "./ui/DraftBar.svelte";
  import type { NavItemMeta } from "./ui/types";
  import Row from "./ui/Row.svelte";
  import Section from "./ui/Section.svelte";
  import HardeningView from "./ui/views/HardeningView.svelte";
  import KeepAwakeView from "./ui/views/KeepAwakeView.svelte";
  import LockAppearanceView from "./ui/views/LockAppearanceView.svelte";
  import PauseAppsView from "./ui/views/PauseAppsView.svelte";
  import StatusHomeView from "./ui/views/StatusHomeView.svelte";
  import UnlockMethodsView from "./ui/views/UnlockMethodsView.svelte";
  import UpdatesView from "./ui/views/UpdatesView.svelte";
  import type { UiTone } from "./ui/types";
  import Wizard from "./Wizard.svelte";

  const APP_ROUTES = [
    ui.navStatus,
    ui.navLook,
    ui.navUnlock,
    ui.navKeepAwake,
    ui.navPause,
    ui.navHardening,
    ui.navUpdates,
    ui.navAbout,
  ] as const;
  type AppRoute = (typeof APP_ROUTES)[number];

  const HASH_TO_ROUTE: Record<string, AppRoute> = {
    "#status-section": ui.navStatus,
    "#look-section": ui.navLook,
    "#unlock-section": ui.navUnlock,
    "#keep-awake-section": ui.navKeepAwake,
    "#pause-section": ui.navPause,
    "#hardening-section": ui.navHardening,
    "#updates-section": ui.navUpdates,
    "#about-section": ui.navAbout,
  };
  const ROUTE_TO_HASH: Record<AppRoute, string> = {
    [ui.navStatus]: "#status-section",
    [ui.navLook]: "#look-section",
    [ui.navUnlock]: "#unlock-section",
    [ui.navKeepAwake]: "#keep-awake-section",
    [ui.navPause]: "#pause-section",
    [ui.navHardening]: "#hardening-section",
    [ui.navUpdates]: "#updates-section",
    [ui.navAbout]: "#about-section",
  };

  function routeFromHash(): AppRoute {
    if (typeof window === "undefined") return ui.navStatus;
    return HASH_TO_ROUTE[window.location.hash] ?? ui.navStatus;
  }

  const NAV_META: Record<AppRoute, NavItemMeta> = {
    [ui.navStatus]: { icon: "shield", subtitle: "Readiness & quick lock", group: "Protection" },
    [ui.navLook]: { icon: "monitor", subtitle: "Cover, shortcut & auto-lock", group: "Protection" },
    [ui.navUnlock]: { icon: "key", subtitle: "Hello, password & PIN", group: "Protection" },
    [ui.navKeepAwake]: { icon: "bolt", subtitle: "Power, battery & network", group: "Behavior" },
    [ui.navPause]: { icon: "pause", subtitle: "Quiet background apps", group: "Behavior" },
    [ui.navHardening]: { icon: "sliders", subtitle: "Input & policy guards", group: "Behavior" },
    [ui.navUpdates]: { icon: "download", subtitle: "Version & channels", group: "App" },
    [ui.navAbout]: { icon: "info", subtitle: "Background service details", group: "App" },
  };

  let currentRoute: AppRoute = routeFromHash();
  let appShell: AppShell<AppRoute> | undefined;

  function navigateRoute(next: AppRoute): boolean {
    if (next !== currentRoute && draftDirty && !draftSaving && !controlsDisabled) {
      draftAttention += 1;
      return false;
    }
    currentRoute = next;
    hideRevealedPin();
    if (next === ui.navPause) {
      void refreshRunningApps();
    }
    if (typeof window !== "undefined") {
      const targetHash = ROUTE_TO_HASH[next];
      if (window.location.hash !== targetHash) {
        window.history.replaceState(null, "", targetHash);
      }
    }
    return true;
  }

  function discardDraft() {
    draft = cloneSettings(view.settings);
    draftDirty = false;
    draftAttention = 0;
  }

  function handleGlobalKeydown(event: KeyboardEvent) {
    if (
      (event.ctrlKey || event.metaKey) &&
      event.key.toLowerCase() === "s" &&
      !event.altKey &&
      !wizardOpen
    ) {
      if (draftDirty && !draftSaving && !controlsDisabled) {
        event.preventDefault();
        void saveSettingsForm();
      }
    }
  }

  async function refreshRunningApps() {
    if (!bridge.listRunningApps) return;
    await bridge.listRunningApps();
    view = bridge.current();
  }

  const bridge = createIpcBridge();
  let supported = true;
  let platformMessage: string | null = null;
  let view: OwnerView = bridge.current();
  let draft: UserSettings = cloneSettings(view.settings);
  let draftDirty = false;
  let draftAttention = 0;
  let draftSaving = false;
  let draftGen = 0;
  let latestFormSaveSeq = 0;
  let saveSuccessVisible = false;
  let pin = "";
  let pinInputGen = 0;
  let latestPinSeq = 0;
  let pinSavedMessage = false;
  let revealedPin: string | null = null;
  let revealingPin = false;
  let revealPinError: string | null = null;
  let revealTimer: ReturnType<typeof setTimeout> | null = null;
  let revealIntent = 0;
  let autostartEnabled: boolean | null = null;
  let startupPending = false;
  let checking = false;
  let autostartError: string | null = null;
  let confirmDowngrade = false;

  const BG_PRESETS = [
    { label: "Midnight", value: "#0F1726" },
    { label: "Obsidian", value: "#000000" },
    { label: "Slate", value: "#1E293B" },
    { label: "Charcoal", value: "#18181B" },
    { label: "Forest", value: "#0B1F1A" },
    { label: "Plum", value: "#1E102A" },
  ] as const;

  const TEXT_PRESETS = [
    { label: "White", value: "#FFFFFF" },
    { label: "Silver", value: "#CBD5E1" },
    { label: "Warm", value: "#FEF3C7" },
    { label: "Mint", value: "#A7F3D0" },
    { label: "Sky", value: "#BAE6FD" },
  ] as const;

  function hexToRgba(hex: string, alpha: number): string {
    const clean = /^#[0-9a-fA-F]{6}$/.test(hex) ? hex : "#0F1726";
    const r = parseInt(clean.slice(1, 3), 16);
    const g = parseInt(clean.slice(3, 5), 16);
    const b = parseInt(clean.slice(5, 7), 16);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }
  let unlockFieldError: string | null = null;
  let wizardMounted = false;
  $: if (wizardOpen && view.settingsLoaded) wizardMounted = true;
  let wizardOpen =
    typeof window !== "undefined" &&
    new URLSearchParams(window.location.search).get("wizard") === "1";

  const ALL_UNLOCK_METHODS = ["windows_hello", "os_password", "softlock_pin"] as const;
  type UnlockMethodKey = (typeof ALL_UNLOCK_METHODS)[number];

  function unlockMethodLabel(id: UnlockMethodKey): string {
    if (id === "windows_hello") return ui.unlockMethodHello;
    if (id === "os_password") return ui.unlockMethodPassword;
    return `${product.productName} ${ui.unlockMethodPin}`;
  }

  function orderedUnlockMethods(enabled: string[]): UnlockMethodKey[] {
    const present = enabled.filter((m): m is UnlockMethodKey =>
      (ALL_UNLOCK_METHODS as readonly string[]).includes(m),
    );
    const rest = ALL_UNLOCK_METHODS.filter((m) => !present.includes(m));
    return [...present, ...rest];
  }

  function toggleUnlockMethod(id: UnlockMethodKey, checked: boolean) {
    unlockFieldError = null;
    if (!checked && draft.unlock.methods.length <= 1 && draft.unlock.methods.includes(id)) {
      unlockFieldError = ui.unlockLastMethodError;
      return;
    }
    updateDraft((s) => {
      if (checked) {
        if (!s.unlock.methods.includes(id)) {
          s.unlock.methods = [...s.unlock.methods, id];
        }
      } else {
        s.unlock.methods = s.unlock.methods.filter((m) => m !== id);
      }
      s.unlock.softlock_pin_enabled = s.unlock.methods.includes("softlock_pin");
    });
  }

  function moveUnlockMethod(id: UnlockMethodKey, delta: -1 | 1) {
    unlockFieldError = null;
    const index = draft.unlock.methods.indexOf(id);
    if (index < 0) return;
    const target = index + delta;
    if (target < 0 || target >= draft.unlock.methods.length) return;
    updateDraft((s) => {
      const next = [...s.unlock.methods];
      const [item] = next.splice(index, 1);
      next.splice(target, 0, item);
      s.unlock.methods = next;
    });
  }

  async function approveSensitiveChange() {
    const submitDraftGen = draftGen;
    const seq = ++latestFormSaveSeq;
    saveSuccessVisible = false;
    const res = await bridge.confirmSensitiveChange(true);
    view = bridge.current();
    if (
      seq === latestFormSaveSeq &&
      res.settingsSaved &&
      res.lastSaveOp?.kind === "succeeded"
    ) {
      if (draftGen === submitDraftGen) {
        draft = cloneSettings(res.settings);
        draftDirty = false;
        saveSuccessVisible = true;
      }
    }
  }

  function cancelSensitiveChange() {
    latestFormSaveSeq++;
    draftGen++;
    saveSuccessVisible = false;
    view = bridge.cancelSensitiveConfirmation();
    draft = cloneSettings(view.settings);
    draftDirty = false;
  }

  function isAppSelectedForPause(path: string): boolean {
    return draft.pause.apps.some((app) => app.path === path);
  }

  function pauseModeForApp(path: string): "efficiency" | "suspend" {
    return draft.pause.apps.find((app) => app.path === path)?.mode ?? "efficiency";
  }

  function togglePauseApp(path: string, checked: boolean) {
    updateDraft((s) => {
      if (checked) {
        if (!s.pause.apps.some((app) => app.path === path)) {
          s.pause.apps = [...s.pause.apps, { path, mode: "efficiency" }];
        }
      } else {
        s.pause.apps = s.pause.apps.filter((app) => app.path !== path);
      }
    });
  }

  function setPauseAppMode(path: string, mode: "efficiency" | "suspend") {
    updateDraft((s) => {
      s.pause.apps = s.pause.apps.map((app) => (app.path === path ? { ...app, mode } : app));
    });
  }

  $: controlsDisabled = !view.editing || !supported;
  $: lockIndicator = view.state === "Unlocked" ? "off" : view.state === "Locked" ? "on" : "unknown";

  async function readStartup() {
    startupPending = true;
    autostartEnabled = await bridge.getAutostart();
    autostartError = autostartEnabled === null ? ui.startupUnknown : null;
    startupPending = false;
  }

  async function recheck() {
    checking = true;
    try {
      if (autostartEnabled === null && !startupPending) void readStartup();
      await bridge.recheck?.();
    } finally {
      checking = false;
    }
  }
  $: previewOpacity =
    draft.lock.display === "opaque"
      ? 1
      : draft.lock.display === "dimmed"
        ? draft.lock.dim_percent / 100
        : 0.08;

  onMount(() => {
    void loadPlatformStatus(bridge.kind).then((status) => {
      supported = status.supported;
      platformMessage = status.supported ? null : status.message;
    });
    void readStartup();
    const blur = () => { if (revealedPin) hideRevealedPin(); };
    const visibility = () => { if (document.hidden) hideRevealedPin(); };
    const escape = (e: KeyboardEvent) => { if (e.key === "Escape") hideRevealedPin(); };
    window.addEventListener("blur", blur);
    window.addEventListener("pagehide", hideRevealedPin);
    window.addEventListener("hashchange", hideRevealedPin);
    window.addEventListener("keydown", escape);
    document.addEventListener("visibilitychange", visibility);
    const unsub = bridge.subscribe((next) => {
      view = next;
      if (!next.editing || next.quit) {
        pin = "";
        hideRevealedPin();
      }
      if (!draftDirty) {
        draft = cloneSettings(next.settings);
        draftDirty = false;
      } else {
        draft = {
          ...draft,
          updates: { ...next.settings.updates },
        };
      }
    });
    const syncHash = () => {
      const next = routeFromHash();
      if (next !== currentRoute) {
        if (draftDirty && !draftSaving && !controlsDisabled) {
          draftAttention += 1;
          window.history.replaceState(null, "", ROUTE_TO_HASH[currentRoute]);
          return;
        }
        currentRoute = next;
        void appShell?.focusHeading();
      }
    };
    const warnBeforeUnload = (event: BeforeUnloadEvent) => {
      if (draftDirty) {
        event.preventDefault();
        event.returnValue = "";
      }
    };
    window.addEventListener("hashchange", syncHash);
    window.addEventListener("beforeunload", warnBeforeUnload);
    return () => {
      unsub();
      window.removeEventListener("hashchange", syncHash);
      window.removeEventListener("beforeunload", warnBeforeUnload);
      hideRevealedPin();
      window.removeEventListener("blur", blur);
      window.removeEventListener("pagehide", hideRevealedPin);
      window.removeEventListener("hashchange", hideRevealedPin);
      window.removeEventListener("keydown", escape);
      document.removeEventListener("visibilitychange", visibility);
    };
  });

  function hideRevealedPin() {
    revealIntent++;
    revealingPin = false;
    revealPinError = null;
    revealedPin = null;
    if (revealTimer) {
      clearTimeout(revealTimer);
      revealTimer = null;
    }
  }

  async function viewSavedPin() {
    if (revealedPin) {
      hideRevealedPin();
      return;
    }
    if (revealingPin || !view.editing || document.hidden) return;
    const intent = ++revealIntent;
    revealingPin = true;
    revealPinError = null;
    const res = await bridge.revealPin();
    if (intent !== revealIntent) return;
    revealingPin = false;
    if (!view.editing || document.hidden || !document.hasFocus()) return;
    if (res.pin !== null) {
      revealedPin = res.pin;
      if (revealTimer) clearTimeout(revealTimer);
      revealTimer = setTimeout(() => {
        revealedPin = null;
        revealTimer = null;
      }, 15000);
    } else {
      revealPinError = res.error ?? "Could not view PIN.";
    }
  }

  async function toggleAutostart(event: Event) {
    if (controlsDisabled || startupPending || autostartEnabled === null) return;
    const checked = (event.currentTarget as HTMLInputElement).checked;
    startupPending = true;
    autostartError = null;
    try {
      const res = await bridge.setAutostart(checked);
      autostartEnabled = res.enabled;
      autostartError = res.error;
    } finally {
      startupPending = false;
    }
  }

  async function lockFromApp() {
    await bridge.lock("App");
    view = bridge.current();
  }

  async function lockFromTray() {
    await bridge.lock("Tray");
    view = bridge.current();
  }

  async function lockForReal() {
    await bridge.hardLock();
    view = bridge.current();
  }

  async function savePin() {
    hideRevealedPin();
    pinSavedMessage = false;
    const seq = ++latestPinSeq;
    const inputGen = ++pinInputGen;
    const before = view.setPinCount;
    const candidate = pin;
    pin = "";
    const result = await bridge.setPin(candidate);
    view = bridge.current();
    if (
      seq === latestPinSeq &&
      inputGen === pinInputGen &&
      result.lastPinOp?.kind === "succeeded" &&
      result.fieldError === null &&
      result.setPinCount > before
    ) {
      pinSavedMessage = true;
    }
  }

  function quit() {
    view = bridge.quit();
  }

  function updateDraft(mutator: (next: UserSettings) => void) {
    const next = cloneSettings(draft);
    mutator(next);
    draft = next;
    draftGen++;
    draftDirty = true;
    saveSuccessVisible = false;
  }

  async function saveSettingsForm() {
    const submitDraftGen = draftGen;
    const seq = ++latestFormSaveSeq;
    saveSuccessVisible = false;
    draftSaving = true;
    try {
      const submitted = cloneSettings(draft);
      const res = await bridge.saveSettings(submitted);
      view = bridge.current();
      if (
        seq === latestFormSaveSeq &&
        res.settingsSaved &&
        res.lastSaveOp?.kind === "succeeded"
      ) {
        if (draftGen === submitDraftGen) {
          draft = cloneSettings(res.settings);
          draftDirty = false;
          draftAttention = 0;
          saveSuccessVisible = true;
        }
      }
    } finally {
      if (seq === latestFormSaveSeq) {
        draftSaving = false;
      }
    }
  }

  async function openPreviewWindow() {
    await bridge.openPreview(draft.lock);
    view = bridge.current();
  }

  function onDisplayModeChange(mode: ScreenDisplayMode) {
    updateDraft((s) => {
      s.lock.display = mode;
    });
  }

  function onKeepDisplayChange(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value as TriStateValue;
    updateDraft((s) => {
      s.keep_awake.keep_display_on = value;
    });
  }

  function onHeatCheckChange(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value as HeatCheckMode;
    updateDraft((s) => {
      s.keep_awake.heat_check = value;
    });
  }

  function onPowerButtonChange(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value as PowerButtonMode;
    updateDraft((s) => {
      s.hardening.power_button = value;
    });
  }

  async function checkUpdates() {
    confirmDowngrade = false;
    await bridge.checkUpdates();
    view = bridge.current();
  }

  async function installUpdate() {
    await bridge.installUpdate(confirmDowngrade);
    view = bridge.current();
  }

  async function changeChannel(event: Event) {
    const target = event.currentTarget as HTMLSelectElement;
    const channel: UpdateChannelName = target.value === "dev" ? "dev" : "stable";
    confirmDowngrade = false;
    await bridge.setUpdateChannel(channel);
    view = bridge.current();
    target.value = view.update.channel;
  }

  async function changeAutoCheck(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    await bridge.setUpdateAutoCheck(target.checked);
    view = bridge.current();
    target.checked = view.update.autoCheck;
  }
  $: builtAppVersion = typeof __APP_VERSION__ === "string" && __APP_VERSION__ ? __APP_VERSION__ : "";
  $: effectiveAppVersion = builtAppVersion || view.update.currentVersion || "Unavailable";
  $: effectiveServiceVersion =
    view.serviceRunning && view.serviceVersion ? view.serviceVersion : "Unavailable";
  $: statusUnknown = !view.serviceRunning || view.state === "Unknown";
  $: statusConfirmedLocked = view.serviceRunning && view.locked && view.state === "Locked";
  $: statusTone = (
    statusConfirmedLocked
      ? "good"
      : statusUnknown ||
          view.state === "FailingClosed" ||
          view.state === "OsLocked" ||
          view.state === "Recovering"
        ? "warn"
        : "accent"
  ) as UiTone;
  $: hasBlockingAlert = Boolean(
    view.lockError || view.configErrors || view.confirmError || controlsDisabled || platformMessage,
  );
  $: mainData = {
    "data-ipc-bridge": bridge.kind,
    "data-platform-support": supported ? "ready" : "unsupported",
    "data-lock-source": view.lockSource ?? "",
    "data-sources": view.sources,
    "data-set-pin": view.setPinCount,
    "data-quit": view.quit ? "local" : "no",
    "data-service-stop": view.serviceStop ? "true" : "false",
    "data-locked": lockIndicator,
    "data-notice": view.notice,
    "data-editing": view.editing ? "on" : "off",
    "data-config-offer": view.configOffer ? "pending" : "none",
    "data-config-hotkey": view.configHotkey,
    "data-config-result": view.configResult,
    "data-hard-lock": view.hardLockCount,
    "data-display-mode": view.settings.lock.display,
    "data-dim-percent": view.settings.lock.dim_percent,
    "data-show-clock": view.settings.lock.show_clock ? "on" : "off",
    "data-battery-floor": view.settings.keep_awake.battery_floor_percent,
    "data-heat-check": view.settings.keep_awake.heat_check,
    "data-preview-count": view.previewCount,
    "data-service-version": view.serviceVersion ?? "",
    "data-update-channel": view.update.channel,
    "data-update-status": view.update.status,
    "data-update-auto-check": view.update.autoCheck ? "on" : "off",
    "data-unlock-methods": view.settings.unlock.methods.join(","),
    "data-confirm-pending": view.pendingConfirmation ? "yes" : "no",
    "data-pause-enabled": view.settings.pause.enabled ? "on" : "off",
    "data-pause-count": view.settings.pause.apps.length,
    "data-fail-closed-ack": view.failClosedAcknowledged ? "yes" : "no",
    "data-disk-encryption": view.diskEncryption,
  };
</script>

<svelte:window on:keydown={handleGlobalKeydown} />

<AppShell
  bind:this={appShell}
  routes={APP_ROUTES}
  current={currentRoute}
  navMeta={NAV_META}
  statusLabel={statusLine(view)}
  {statusTone}
  statusLive={!hasBlockingAlert}
  statusTestId="status-line"
  {mainData}
  onNavigate={navigateRoute}
>
  {#snippet headerActions()}
    <span class="service-pill" data-testid="service-line">{serviceLine(view)}</span>
  {/snippet}
    {#if wizardOpen && (view.settingsLoaded || bridge.kind === "fake" || wizardMounted)}
      <Wizard
        {bridge}
        {view}
        onFinish={() => {
          wizardOpen = false;
          wizardMounted = false;
          view = bridge.current();
          draft = cloneSettings(view.settings);
          draftDirty = false;
        }}
        onCancel={() => {
          wizardOpen = false;
          wizardMounted = false;
        }}
      />
    {/if}
    {#if platformMessage}
      <p class="banner platform-status" role="status">{platformMessage}</p>
    {/if}

    {#if controlsDisabled}
      <p class="banner locked-banner" data-testid="locked-banner" role="alert">
        {#if view.state === "Locked"}
          {ui.lockedBanner} {ui.stayHere}
        {:else if view.state === "Unknown" && view.transport !== "connecting"}
          {ui.stayHere}
        {:else}
          {ui.readOnly}
        {/if}
      </p>
    {/if}

    {#if view.notice}
      <p class="banner notice-banner" data-testid="hotkey-notice">{view.notice}</p>
    {/if}

    {#if view.update.status === "available" && view.update.availableVersion}
      <p class="banner notice-banner" data-testid="update-banner" role="status">
        {ui.updateAvailable}: {view.update.availableVersion} —
        <a href="#updates-section">{ui.updateBannerAction}</a>
      </p>
    {/if}

    {#if view.powerFallbackNotice}
      <p class="banner notice-banner" data-testid="power-fallback-notice">
        {view.powerFallbackNotice}
      </p>
    {/if}

    {#if view.pauseSummary}
      <section class="card" data-testid="pause-summary" aria-label={ui.pauseSummaryHeading}>
        <h2>{ui.pauseSummaryHeading}</h2>
        {#if view.pauseSummary.paused.length > 0}
          <p data-testid="pause-summary-paused">
            Paused and resumed: {view.pauseSummary.paused.join(", ")}
          </p>
        {/if}
        {#if view.pauseSummary.skipped.length > 0}
          <p data-testid="pause-summary-skipped">
            Skipped: {view.pauseSummary.skipped.map((s) => `${s.path} (${s.reason})`).join(", ")}
          </p>
        {/if}
        {#if view.pauseSummary.resumeFailures.length > 0}
          <p class="field-error" data-testid="pause-summary-failures" role="alert">
            Failed to resume: {view.pauseSummary.resumeFailures.join(", ")}
          </p>
        {/if}
      </section>
    {/if}

    {#if view.lockError}
      <p class="banner error-banner" data-testid="lock-error" role="alert">
        {view.lockError}
      </p>
    {/if}

    {#if view.configErrors}
      <p class="banner error-banner" data-testid="config-errors" role="alert">
        {view.configErrors}
      </p>
    {/if}

    {#if view.confirmError}
      <p class="banner error-banner" data-testid="confirm-error" role="alert">
        {view.confirmError}
      </p>
    {/if}

    {#if view.pendingConfirmation}
      <section
        class="card offer-card"
        data-testid="confirm-sensitive-card"
        aria-labelledby="confirm-sensitive-heading"
      >
        <h2 id="confirm-sensitive-heading">{ui.confirmSensitiveHeading}</h2>
        <p>{ui.confirmSensitiveBody}</p>
        <div class="actions">
          <button
            type="button"
            class="btn primary"
            data-testid="confirm-sensitive-approve"
            onclick={approveSensitiveChange}
          >
            {ui.confirmSensitiveButton}
          </button>
          <button
            type="button"
            class="btn"
            data-testid="confirm-sensitive-cancel"
            onclick={cancelSensitiveChange}
          >
            {ui.confirmSensitiveCancel}
          </button>
        </div>
      </section>
    {/if}

    {#if view.configOffer}
      <section class="card offer-card" aria-label={ui.applyConfig}>
        <p data-testid="config-offer">{ui.applyConfig}</p>
        <div class="actions">
          <button
            type="button"
            class="btn primary"
            data-testid="accept-config" disabled={view.locked || !view.settingsLoaded}
            onclick={() => {
              view = bridge.acceptConfig();
            }}
          >
            {ui.applyConfig}
          </button>
          <button
            type="button"
            class="btn"
            data-testid="decline-config" disabled={view.locked || !view.settingsLoaded}
            onclick={() => {
              view = bridge.declineConfig();
            }}
          >
            {ui.keepConfig}
          </button>
        </div>
      </section>
    {/if}

    {#if bridge.kind === "fake"}
      <section class="card tray-card" data-testid="tray" aria-label="Tray controls">
        <p data-testid="tray-status">{statusLine(view)}</p>
        <p data-testid="tray-service">{serviceLine(view)}</p>
        <div class="actions">
          <button type="button" class="btn" data-testid="tray-lock" disabled={controlsDisabled} onclick={lockFromTray}>
            {ui.lockNow}
          </button>
          <button type="button" class="btn" data-testid="tray-hard-lock" disabled={!view.serviceRunning} onclick={lockForReal}>
            {ui.lockForReal}
          </button>
          <button type="button" class="btn" data-testid="tray-quit" onclick={quit}>
            {ui.quit}
          </button>
        </div>
      </section>
    {/if}

    <section id="status-section" class="route-view" aria-labelledby="status-heading" hidden={currentRoute !== ui.navStatus}>
      {#if bridge.recheck && statusUnknown}
        <button type="button" class="btn" data-testid="recheck" disabled={checking} onclick={recheck}>{ui.checkAgain}</button>
      {/if}
      <StatusHomeView
        {view}
        {draftDirty}
        {controlsDisabled}
        {statusUnknown}
        {autostartEnabled}
        {startupPending}
        {autostartError}
        onLock={lockFromApp}
        onOpenWizard={() => {
          wizardOpen = true;
        }}
        onExportDiagnostics={async () => {
          view = await bridge.exportDiagnostics();
        }}
        onManageUnlock={() => {
          navigateRoute(ui.navUnlock);
        }}
        onToggleAutostart={(event) => void toggleAutostart(event)}
      />
    </section>

    <form
      class="settings-form"
      onsubmit={(event) => {
        event.preventDefault();
        void saveSettingsForm();
      }}
    >
      <section id="look-section" class="route-view" aria-labelledby="look-heading" hidden={currentRoute !== ui.navLook}>
        <h2 id="look-heading" class="sr-only">{ui.lookHeading}</h2>
        <LockAppearanceView
          {draft}
          {controlsDisabled}
          previewError={view.previewError}
          onUpdateDraft={updateDraft}
          onOpenPreview={() => void openPreviewWindow()}
        />
      </section>

      <section id="unlock-section" class="route-view" aria-labelledby="unlock-heading" hidden={currentRoute !== ui.navUnlock}>
        <h2 id="unlock-heading" class="sr-only">{ui.unlockHeading}</h2>
        <UnlockMethodsView
          {view}
          {draft}
          {controlsDisabled}
          {unlockFieldError}
          onPinEdit={() => { pinInputGen++; pinSavedMessage = false; }}
          bind:pin
          {pinSavedMessage}
          {revealedPin}
          {revealingPin}
          {revealPinError}
          onToggleUnlockMethod={toggleUnlockMethod}
          onMoveUnlockMethod={moveUnlockMethod}
          onSavePin={() => void savePin()}
          onViewPin={() => void viewSavedPin()}
        />
      </section>

      <section id="keep-awake-section" class="route-view" aria-labelledby="keep-awake-heading" hidden={currentRoute !== ui.navKeepAwake}>
        <h2 id="keep-awake-heading" class="sr-only">{ui.keepAwakeHeading}</h2>
        <KeepAwakeView
          {draft}
          thermalSources={view.thermalSources}
          {controlsDisabled}
          onUpdateDraft={updateDraft}
        />
      </section>

      <section id="pause-section" class="route-view" aria-labelledby="pause-heading" hidden={currentRoute !== ui.navPause}>
        <h2 id="pause-heading" class="sr-only">{ui.pauseHeading}</h2>
        <PauseAppsView
          {draft}
          runningApps={view.runningApps}
          {controlsDisabled}
          onUpdateDraft={updateDraft}
          onTogglePauseApp={togglePauseApp}
          onSetPauseAppMode={setPauseAppMode}
          onRefreshApps={() => void refreshRunningApps()}
        />
      </section>

      <section id="hardening-section" class="route-view" aria-labelledby="hardening-heading" hidden={currentRoute !== ui.navHardening}>
        <h2 id="hardening-heading" class="sr-only">{ui.hardeningHeading}</h2>
        <HardeningView
          {draft}
          {controlsDisabled}
          onUpdateDraft={updateDraft}
        />
      </section>
    </form>

    <section
      id="updates-section"
      class="route-view updates"
      data-testid="updates-section"
      aria-labelledby="updates-heading"
      hidden={currentRoute !== ui.navUpdates}
    >
      <h2 id="updates-heading" class="sr-only">{ui.updatesHeading}</h2>
      <UpdatesView
        {view}
        {effectiveAppVersion}
        {controlsDisabled}
        bind:confirmDowngrade
        onChangeChannel={(event) => void changeChannel(event)}
        onChangeAutoCheck={(event) => void changeAutoCheck(event)}
        onCheckUpdates={() => void checkUpdates()}
        onInstallUpdate={() => void installUpdate()}
      />
    </section>

    <section
      id="about-section"
      class="route-view about-service"
      aria-labelledby="about-service-heading"
      hidden={currentRoute !== ui.navAbout}
    >
      <div class="about-meta" data-testid="about-metadata">
        <Section title={`${product.productName} for Windows`}>
          <Row label="Application version">
            <span class="sl-tabular" data-testid="about-app-version">
              {effectiveAppVersion}
            </span>
          </Row>
          <Row label="Background service version">
            <span class="sl-tabular" data-testid="about-service-version">
              {effectiveServiceVersion}
            </span>
          </Row>
          <Row label="License">
            <span>Apache 2.0</span>
          </Row>
        </Section>
      </div>
      <div class="about-transparency" data-testid="about-service">
        <h2 id="about-service-heading">{serviceTransparency.title}</h2>
        <p class="about-intro">{serviceTransparency.intro}</p>
        <p class="fail-closed">{serviceTransparency.failClosed}</p>
        {#each serviceTransparency.sections as section (section.id)}
          <article data-testid={`about-section-${section.id}`}>
            <Section title={section.heading} description={section.body}>
              {#if section.items.length > 0}
                <ul class="about-list">
                  {#each section.items as item}
                    <li>{item}</li>
                  {/each}
                </ul>
              {/if}
            </Section>
          </article>
        {/each}
      </div>
    </section>

    {#if saveSuccessVisible}
      <p class="saved-note" data-testid="settings-saved">{ui.settingsSaved}</p>
    {/if}
  {#snippet footer()}
    {#if draftDirty}
      <DraftBar
        discard={discardDraft}
        apply={() => void saveSettingsForm()}
        blocked={controlsDisabled ? ui.lockedBanner : ""}
        pending={draftSaving}
        attention={draftAttention}
      />
    {/if}
  {/snippet}
</AppShell>

<style>
  :global(:root) {
    --bg-mica: var(--bg-cell);
    --bg-card: var(--bg-cell);
    --bg-subtle: var(--bg-grouped);
    --border: var(--line);
    --text-primary: var(--label);
    --text-secondary: var(--label-2);
    --accent-hover: var(--accent);
    --accent-fg: var(--on);
    --danger-bg: var(--bg-grouped);
    --danger-border: var(--bad);
    --danger-text: var(--bad);
    --notice-bg: var(--bg-grouped);
    --notice-border: var(--accent);
    --notice-text: var(--label);
    --focus-ring: var(--accent);
  }

  :global(html) {
    scroll-padding-bottom: 112px;
  }

  :global(body) {
    margin: 0;
    background: var(--bg-cell);
    color: var(--label);
    font-family: var(--font-ui);
    line-height: 1.47;
  }

  .service-pill {
    margin: 0;
    font-size: var(--text-meta);
    color: var(--label-2);
  }

  .about-meta {
    margin-bottom: 24px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--line);
  }

  .settings-form {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .card {
    background: var(--bg-card);
    backdrop-filter: blur(12px);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 1.25rem;
  }

  h2 {
    margin: 0 0 0.75rem;
    font-size: 1.125rem;
    font-weight: 600;
  }

  h3 {
    margin: 0.75rem 0 0.35rem;
    font-size: 1rem;
    font-weight: 600;
  }

  .banner {
    margin: 0;
    padding: 0.75rem 1rem;
    border-radius: 8px;
    border: 1px solid var(--notice-border);
    background: var(--notice-bg);
    color: var(--notice-text);
    font-weight: 500;
  }

  .error-banner,
  .locked-banner {
    border-color: var(--danger-border);
    background: var(--danger-bg);
    color: var(--danger-text);
  }

  .status-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 0.75rem;
    margin: 0 0 1rem;
  }

  .status-grid dt {
    font-size: 0.8125rem;
    color: var(--text-secondary);
  }

  .status-grid dd {
    margin: 0.15rem 0 0;
    font-weight: 600;
  }

  .field {
    margin: 0.75rem 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .inline-form {
    margin-top: 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    max-width: 320px;
  }

  fieldset.radio-group {
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.75rem 1rem;
    margin: 0 0 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  legend {
    padding: 0 0.35rem;
    font-weight: 600;
  }

  .radio-row,
  .checkbox-row {
    display: flex;
    align-items: flex-start;
    gap: 0.6rem;
    margin: 0.4rem 0;
    cursor: pointer;
  }

  .radio-row span,
  .checkbox-row span {
    display: flex;
    flex-direction: column;
  }

  input[type="text"],
  input[type="password"],
  select {
    font: inherit;
    padding: 0.45rem 0.65rem;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg-card);
    color: var(--text-primary);
    max-width: 420px;
  }

  input[type="range"] {
    max-width: 320px;
    accent-color: var(--accent);
  }

  input[type="checkbox"],
  input[type="radio"] {
    accent-color: var(--accent);
    margin-top: 0.2rem;
  }

  .hint {
    margin: 0.2rem 0 0;
    font-size: 0.875rem;
    color: var(--text-secondary);
  }

  .field-error {
    margin: 0.35rem 0 0;
    font-size: 0.875rem;
    font-weight: 600;
    color: var(--danger-text);
  }

  .saved-note {
    margin: 0.5rem 0 0;
    font-size: 0.875rem;
    font-weight: 600;
    color: var(--accent);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    margin-top: 0.85rem;
  }

  .btn {
    font: inherit;
    font-weight: 600;
    padding: 0.5rem 1rem;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg-subtle);
    color: var(--text-primary);
    cursor: pointer;
    transition: background-color 120ms ease;
  }

  .btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-fg);
  }

  .btn.primary:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .btn:disabled,
  input:disabled,
  select:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .preview-frame {
    position: relative;
    margin-top: 1rem;
    height: 150px;
    border-radius: 8px;
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .preview-desktop {
    position: absolute;
    inset: 0;
    background: linear-gradient(135deg, #1b344d 0%, #2b5073 55%, #3c6991 100%);
  }

  .preview-overlay {
    position: relative;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0.75rem;
    text-align: center;
    color: #ffffff;
  }

  .preview-card-inner {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.2rem;
    padding: 0.5rem 1rem;
    border-radius: 8px;
    background: rgba(12, 18, 30, 0.82);
  }

  .preview-title,
  .preview-clock,
  .preview-caption,
  .preview-message {
    margin: 0;
  }

  .preview-title {
    font-weight: 600;
  }

  .preview-clock {
    font-size: 1.5rem;
    font-weight: 700;
  }

  .thermal-box {
    margin: 0.75rem 0;
    padding: 0.75rem 1rem;
    border-radius: 8px;
    background: var(--bg-subtle);
  }

  .thermal-box h3 {
    margin-top: 0;
  }

  .disclosure {
    margin-top: 0.5rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.6rem 0.9rem;
  }

  .disclosure summary {
    font-weight: 600;
    cursor: pointer;
  }

  .disclosure-body {
    margin-top: 0.75rem;
  }

  .update-box {
    margin-top: 0.75rem;
    padding: 0.75rem 1rem;
    border-radius: 8px;
    background: var(--bg-subtle);
  }

  .method-list {
    list-style: none;
    padding: 0;
    margin: 0.75rem 0;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  .method-row {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem 0.75rem;
    border: 1px solid var(--border);
    border-radius: 8px;
  }

  .method-actions {
    display: flex;
    gap: 0.35rem;
  }

  .autostart-block {
    margin-top: 1rem;
    padding-top: 0.9rem;
    border-top: 1px solid var(--border);
  }

  .revealed-pin-box {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding: 0.65rem 0.85rem;
    border: 1px solid var(--border);
    border-radius: 0.5rem;
    background: var(--surface-subtle, rgba(255, 255, 255, 0.04));
  }

  .revealed-pin-value {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 1.15rem;
    letter-spacing: 0.14em;
    font-weight: 600;
  }

  .color-row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .color-row input[type="color"] {
    width: 2.2rem;
    height: 2.2rem;
    padding: 0.1rem;
    border: 1px solid var(--border);
    border-radius: 0.45rem;
    background: transparent;
    cursor: pointer;
  }

  .swatch {
    width: 1.65rem;
    height: 1.65rem;
    border-radius: 999px;
    border: 2px solid rgba(255, 255, 255, 0.25);
    cursor: pointer;
    padding: 0;
  }

  .swatch[data-active="true"] {
    border-color: var(--focus-ring, #60a5fa);
    box-shadow: 0 0 0 2px rgba(96, 165, 250, 0.35);
  }

  .preview-date {
    margin: 0.15rem 0 0.5rem;
    font-size: 0.9rem;
    opacity: 0.9;
  }

  .route-view {
    padding: 4px 0 16px;
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  .about-transparency {
    margin-top: 20px;
    display: grid;
    gap: 12px;
  }

  .about-intro {
    margin: 4px 0 0;
    color: var(--label-2);
    line-height: 1.5;
  }

  .about-list {
    margin: 10px 0 4px;
    padding-inline-start: 20px;
    color: var(--label-2);
    display: grid;
    gap: 6px;
    line-height: 1.5;
  }

  :global(:focus-visible) {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }

  @media (prefers-reduced-motion: reduce) {
    :global(*),
    :global(*::before),
    :global(*::after) {
      animation: none !important;
      transition: none !important;
      scroll-behavior: auto !important;
    }
  }
</style>
