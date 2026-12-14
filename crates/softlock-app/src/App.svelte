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
  import Wizard from "./Wizard.svelte";

  const bridge = createIpcBridge();
  let supported = true;
  let platformMessage: string | null = null;
  let view: OwnerView = bridge.current();
  let draft: UserSettings = cloneSettings(view.settings);
  let draftDirty = false;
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
    return () => {
      unsub();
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
    const checked = (event.currentTarget as HTMLInputElement).checked;
    autostartError = null;
    startupPending = true;
    const res = await bridge.setAutostart(checked);
    startupPending = false;
    autostartEnabled = res.enabled;
    autostartError = res.error;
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
        saveSuccessVisible = true;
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
</script>

<div class="shell">
  <a class="skip-link" href="#main-content">{ui.skipToContent}</a>

  <header class="sidebar">
    <div class="brand">
      <h1>{product.productName}</h1>
      <p class="status-pill" data-locked={lockIndicator}>
        <span aria-live="polite" aria-atomic="true" data-testid="status-line">{statusLine(view)}</span>
      </p>
      <p class="service-pill" data-testid="service-line">{serviceLine(view)}</p>
    </div>

    <nav aria-label={ui.navLabel}>
      <ul>
        <li><a href="#status-section">{ui.navStatus}</a></li>
        <li><a href="#look-section">{ui.navLook}</a></li>
        <li><a href="#unlock-section">{ui.navUnlock}</a></li>
        <li><a href="#keep-awake-section">{ui.navKeepAwake}</a></li>
        <li><a href="#pause-section">{ui.navPause}</a></li>
        <li><a href="#hardening-section">{ui.navHardening}</a></li>
        <li><a href="#updates-section">{ui.navUpdates}</a></li>
        <li><a href="#about-section">{ui.navAbout}</a></li>
      </ul>
    </nav>
  </header>

  <main
    id="main-content"
    tabindex="-1"
    data-ipc-bridge={bridge.kind}
    data-platform-support={supported ? "ready" : "unsupported"}
    data-lock-source={view.lockSource ?? ""}
    data-sources={view.sources}
    data-set-pin={view.setPinCount}
    data-quit={view.quit ? "local" : "no"}
    data-service-stop={view.serviceStop ? "true" : "false"}
    data-locked={lockIndicator}
    data-notice={view.notice}
    data-editing={view.editing ? "on" : "off"}
    data-config-offer={view.configOffer ? "pending" : "none"}
    data-config-hotkey={view.configHotkey}
    data-config-result={view.configResult}
    data-hard-lock={view.hardLockCount}
    data-display-mode={view.settings.lock.display}
    data-dim-percent={view.settings.lock.dim_percent}
    data-show-clock={view.settings.lock.show_clock ? "on" : "off"}
    data-battery-floor={view.settings.keep_awake.battery_floor_percent}
    data-heat-check={view.settings.keep_awake.heat_check}
    data-preview-count={view.previewCount}
    data-service-version={view.serviceVersion ?? ""}
    data-update-channel={view.update.channel}
    data-update-status={view.update.status}
    data-update-auto-check={view.update.autoCheck ? "on" : "off"}
    data-unlock-methods={view.settings.unlock.methods.join(",")}
    data-confirm-pending={view.pendingConfirmation ? "yes" : "no"}
    data-pause-enabled={view.settings.pause.enabled ? "on" : "off"}
    data-pause-count={view.settings.pause.apps.length}
    data-fail-closed-ack={view.failClosedAcknowledged ? "yes" : "no"}
    data-disk-encryption={view.diskEncryption}
  >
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

    <section id="status-section" class="card" aria-labelledby="status-heading">
      <h2 id="status-heading">{ui.statusHeading}</h2>
      <dl class="status-grid">
        <div>
          <dt>{ui.serviceVersionLabel}</dt>
          <dd data-testid="service-version">{view.serviceVersion ?? ui.unknownValue}</dd>
        </div>
        <div>
          <dt>{ui.lastSelfCheckLabel}</dt>
          <dd data-testid="last-self-check">
            {view.lastSelfCheckUtcMs !== null
              ? formatLocalClock(view.lastSelfCheckUtcMs)
              : ui.unknownValue}
          </dd>
        </div>
      </dl>

      <div class="actions">
        <button type="button" class="btn primary" data-testid="lock" disabled={controlsDisabled} onclick={lockFromApp}>
          {ui.lock}
        </button>
        {#if bridge.recheck}
          <button type="button" class="btn" data-testid="recheck" disabled={checking} onclick={recheck}>{ui.checkAgain}</button>
        {/if}
        <button
          type="button"
          class="btn"
          data-testid="open-wizard" disabled={controlsDisabled}
          onclick={() => {
            hideRevealedPin();
            wizardOpen = true;
          }}
        >
          {ui.runWizardButton}
        </button>
        <button
          type="button"
          class="btn"
          data-testid="export-diagnostics"
          onclick={async () => {
            await bridge.exportDiagnostics();
            view = bridge.current();
          }}
        >
          {ui.exportDiagnosticsButton}
        </button>
      </div>
      {#if view.diagnosticsPath}
        <p class="save-confirm" role="status" data-testid="diagnostics-status">
          {ui.exportDiagnosticsDone.replace("{path}", view.diagnosticsPath)}
        </p>
      {/if}

      <form
        class="inline-form"
        onsubmit={(event) => {
          event.preventDefault();
          void savePin();
        }}
      >
        <label for="pin-input">
          {ui.pinLabel}
        </label>
        <input
          id="pin-input"
          data-testid="pin"
          type="password"
          bind:value={pin}
          oninput={() => {
            pinInputGen++;
            pinSavedMessage = false;
          }}
          autocomplete="off"
          disabled={controlsDisabled}
        />
        {#if pinErrorText(view.fieldError)}
          <p class="field-error" data-testid="pin-error" role="alert">
            {pinErrorText(view.fieldError)}
          </p>
        {:else if pinSavedMessage}
          <p class="save-confirm" data-testid="pin-saved" role="status">
            {ui.settingsSaved}
          </p>
        {/if}
        <div class="actions">
          <button type="submit" class="btn" data-testid="set-pin" disabled={controlsDisabled}>
            {ui.setPin}
          </button>
          <button
            type="button"
            class="btn"
            data-testid="view-pin"
            disabled={controlsDisabled || revealingPin}
            onclick={viewSavedPin}
          >
            {revealedPin ? ui.hidePin : ui.viewPin}
          </button>
        </div>
        {#if revealingPin}
          <p class="hint" role="status">{ui.viewingPinPrompt}</p>
        {/if}
        {#if revealedPin !== null}
          <div class="revealed-pin-box" data-testid="revealed-pin">
            <span class="hint">{ui.revealedPinLabel}</span>
            <code class="revealed-pin-value">{revealedPin}</code>
          </div>
        {/if}
        {#if revealPinError}
          <p class="field-error" data-testid="reveal-pin-error" role="alert">{revealPinError}</p>
        {/if}
      </form>

      <div class="autostart-block">
        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="autostart-toggle"
            checked={autostartEnabled === true}
            indeterminate={autostartEnabled === null}
            disabled={startupPending || autostartEnabled === null}
            onchange={toggleAutostart}
          />
          <span>
            <strong>{ui.autostartLabel}</strong>
            <span class="hint">{ui.autostartHint}</span>
          </span>
        </label>
        {#if autostartError}
          <p class="field-error" role="alert">{autostartError}</p>
        {/if}
      </div>
    </section>

    <form
      class="settings-form"
      onsubmit={(event) => {
        event.preventDefault();
        void saveSettingsForm();
      }}
    >
      <section id="look-section" class="card" aria-labelledby="look-heading">
        <h2 id="look-heading">{ui.lookHeading}</h2>

        <fieldset class="radio-group" disabled={controlsDisabled}>
          <legend>{ui.displayModeLegend}</legend>
          <label class="radio-row">
            <input
              type="radio"
              name="display-mode"
              value="opaque"
              data-testid="display-opaque"
              checked={draft.lock.display === "opaque"}
              onchange={() => onDisplayModeChange("opaque")}
            />
            <span>
              <strong>{ui.displayOpaque}</strong>
              <span class="hint">{ui.displayOpaqueDesc}</span>
            </span>
          </label>
          <label class="radio-row">
            <input
              type="radio"
              name="display-mode"
              value="dimmed"
              data-testid="display-dimmed"
              checked={draft.lock.display === "dimmed"}
              onchange={() => onDisplayModeChange("dimmed")}
            />
            <span>
              <strong>{ui.displayDimmed}</strong>
              <span class="hint">{ui.displayDimmedDesc}</span>
            </span>
          </label>
          <label class="radio-row">
            <input
              type="radio"
              name="display-mode"
              value="transparent"
              data-testid="display-transparent"
              checked={draft.lock.display === "transparent"}
              onchange={() => onDisplayModeChange("transparent")}
            />
            <span>
              <strong>{ui.displayTransparent}</strong>
              <span class="hint">{ui.displayTransparentDesc}</span>
            </span>
          </label>
        </fieldset>

        <div class="field">
          <label for="dim-percent-input">
            {ui.dimPercentLabel}:
            <span class="range-value" data-testid="dim-percent-value">{draft.lock.dim_percent}%</span>
          </label>
          <input
            id="dim-percent-input"
            type="range"
            min="10"
            max="90"
            step="5"
            data-testid="dim-percent"
            value={draft.lock.dim_percent}
            disabled={controlsDisabled || draft.lock.display !== "dimmed"}
            oninput={(event) => {
              const val = Number((event.currentTarget as HTMLInputElement).value);
              updateDraft((s) => {
                s.lock.dim_percent = val;
              });
            }}
          />
        </div>

        <div class="field">
          <label for="lock-message-input">{ui.lockMessageLabel}</label>
          <input
            id="lock-message-input"
            type="text"
            maxlength="200"
            placeholder={ui.lockMessagePlaceholder}
            data-testid="lock-message"
            value={draft.lock.message}
            disabled={controlsDisabled}
            oninput={(event) => {
              const val = (event.currentTarget as HTMLInputElement).value;
              updateDraft((s) => {
                s.lock.message = val;
              });
            }}
          />
        </div>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="show-clock"
            checked={draft.lock.show_clock}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.lock.show_clock = checked;
              });
            }}
          />
          <span>{ui.showClockLabel}</span>
        </label>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="clock-24h"
            checked={draft.lock.clock_24h}
            disabled={controlsDisabled || !draft.lock.show_clock}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.lock.clock_24h = checked;
              });
            }}
          />
          <span>{ui.clock24hLabel}</span>
        </label>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="show-date"
            checked={draft.lock.show_date}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.lock.show_date = checked;
              });
            }}
          />
          <span>{ui.showDateLabel}</span>
        </label>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="show-unlock-hint"
            checked={draft.lock.show_unlock_hint}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.lock.show_unlock_hint = checked;
              });
            }}
          />
          <span>{ui.showUnlockHintLabel}</span>
        </label>

        <div class="field">
          <label for="bg-color-input">{ui.backgroundColorLabel}</label>
          <div class="color-row">
            <input
              id="bg-color-input"
              type="color"
              data-testid="bg-color"
              value={draft.lock.background_color}
              disabled={controlsDisabled || draft.lock.display === "transparent"}
              oninput={(event) => {
                const val = (event.currentTarget as HTMLInputElement).value.toUpperCase();
                updateDraft((s) => {
                  s.lock.background_color = val;
                });
              }}
            />
            {#each BG_PRESETS as preset}
              <button
                type="button"
                class="swatch"
                title={preset.label}
                aria-label={preset.label}
                disabled={controlsDisabled || draft.lock.display === "transparent"}
                data-active={draft.lock.background_color.toUpperCase() === preset.value}
                style={`background-color: ${preset.value};`}
                onclick={() => {
                  updateDraft((s) => {
                    s.lock.background_color = preset.value;
                  });
                }}
              ></button>
            {/each}
          </div>
        </div>

        <div class="field">
          <label for="text-color-input">{ui.textColorLabel}</label>
          <div class="color-row">
            <input
              id="text-color-input"
              type="color"
              data-testid="text-color"
              value={draft.lock.text_color}
              disabled={controlsDisabled}
              oninput={(event) => {
                const val = (event.currentTarget as HTMLInputElement).value.toUpperCase();
                updateDraft((s) => {
                  s.lock.text_color = val;
                });
              }}
            />
            {#each TEXT_PRESETS as preset}
              <button
                type="button"
                class="swatch"
                title={preset.label}
                aria-label={preset.label}
                disabled={controlsDisabled}
                data-active={draft.lock.text_color.toUpperCase() === preset.value}
                style={`background-color: ${preset.value};`}
                onclick={() => {
                  updateDraft((s) => {
                    s.lock.text_color = preset.value;
                  });
                }}
              ></button>
            {/each}
          </div>
        </div>

        <div class="field">
          <label for="text-opacity-input">
            {ui.textOpacityLabel}:
            <span class="range-value" data-testid="text-opacity-value">{draft.lock.text_opacity}%</span>
          </label>
          <input
            id="text-opacity-input"
            type="range"
            min="30"
            max="100"
            step="5"
            data-testid="text-opacity"
            value={draft.lock.text_opacity}
            disabled={controlsDisabled}
            oninput={(event) => {
              const val = Number((event.currentTarget as HTMLInputElement).value);
              updateDraft((s) => {
                s.lock.text_opacity = val;
              });
            }}
          />
          <p class="hint">{ui.textOpacityHint}</p>
        </div>

        <div class="field">
          <label for="lock-hotkey-input">{ui.hotkeyLabel}</label>
          <input
            id="lock-hotkey-input"
            type="text"
            aria-describedby="hotkey-hint"
            data-testid="lock-hotkey"
            value={draft.lock.hotkey}
            disabled={controlsDisabled}
            oninput={(event) => {
              const val = (event.currentTarget as HTMLInputElement).value;
              updateDraft((s) => {
                s.lock.hotkey = val;
              });
            }}
          />
          <p id="hotkey-hint" class="hint">{ui.hotkeyHint}</p>
        </div>

        <div class="preview-frame" data-testid="live-preview-card" aria-label={ui.previewButton}>
          <div class="preview-desktop" aria-hidden="true"></div>
          <div
            class="preview-overlay"
            style={`background-color: ${hexToRgba(draft.lock.background_color, previewOpacity)};`}
          >
            <div
              class="preview-card-inner"
              style={`color: ${draft.lock.text_color}; opacity: ${draft.lock.text_opacity / 100};`}
            >
              <p class="preview-title">{product.productName}</p>
              {#if draft.lock.show_clock}
                <p class="preview-clock" data-testid="preview-clock">
                  {draft.lock.clock_24h ? "14:00" : "2:00 PM"}
                </p>
              {/if}
              {#if draft.lock.show_date}
                <p class="preview-date" data-testid="preview-date">Saturday, December 12</p>
              {/if}
              {#if draft.lock.show_unlock_hint}
                <p class="preview-caption">{ui.previewWindowCaption}</p>
              {/if}
              {#if draft.lock.message}
                <p class="preview-message" data-testid="preview-message">{draft.lock.message}</p>
              {/if}
            </div>
          </div>
        </div>

        <div class="actions">
          <button
            type="button"
            class="btn"
            data-testid="preview-lock-screen"
            disabled={controlsDisabled}
            onclick={openPreviewWindow}
          >
            {ui.previewButton}
          </button>
          <button
            type="submit"
            class="btn primary"
            data-testid="save-settings"
            disabled={controlsDisabled}
          >
            {ui.saveSettings}
          </button>
        </div>
        <p class="hint">{ui.previewHint}</p>
        {#if view.previewError}
          <p class="field-error" data-testid="preview-error" role="alert">{view.previewError}</p>
        {/if}
        {#if saveSuccessVisible && view.settingsSaved}
          <p class="saved-note" data-testid="settings-saved">{ui.settingsSaved}</p>
        {/if}
      </section>

      <section id="unlock-section" class="card" aria-labelledby="unlock-heading">
        <h2 id="unlock-heading">{ui.unlockHeading}</h2>
        <p class="hint">{ui.unlockIntro}</p>

        <ul class="method-list" data-testid="unlock-methods-list">
          {#each orderedUnlockMethods(draft.unlock.methods) as methodId (methodId)}
            {@const enabledIndex = draft.unlock.methods.indexOf(methodId)}
            {@const isEnabled = enabledIndex >= 0}
            <li class="method-row" data-testid={`unlock-row-${methodId}`}>
              <label class="checkbox-row">
                <input
                  type="checkbox"
                  data-testid={`unlock-toggle-${methodId}`}
                  checked={isEnabled}
                  disabled={controlsDisabled}
                  onchange={(event) => {
                    const input = event.currentTarget as HTMLInputElement;
                    toggleUnlockMethod(methodId, input.checked);
                    input.checked = draft.unlock.methods.includes(methodId);
                  }}
                />
                <span>{unlockMethodLabel(methodId)}</span>
              </label>
              <div class="method-actions">
                <button
                  type="button"
                  class="btn"
                  data-testid={`unlock-up-${methodId}`}
                  aria-label={`${ui.moveUp}: ${unlockMethodLabel(methodId)}`}
                  disabled={controlsDisabled || !isEnabled || enabledIndex <= 0}
                  onclick={() => moveUnlockMethod(methodId, -1)}
                >
                  {ui.moveUp}
                </button>
                <button
                  type="button"
                  class="btn"
                  data-testid={`unlock-down-${methodId}`}
                  aria-label={`${ui.moveDown}: ${unlockMethodLabel(methodId)}`}
                  disabled={controlsDisabled ||
                    !isEnabled ||
                    enabledIndex >= draft.unlock.methods.length - 1}
                  onclick={() => moveUnlockMethod(methodId, 1)}
                >
                  {ui.moveDown}
                </button>
              </div>
            </li>
          {/each}
        </ul>

        {#if unlockFieldError}
          <p class="field-error" data-testid="unlock-field-error" role="alert">
            {unlockFieldError}
          </p>
        {/if}

        <div class="actions">
          <button
            type="submit"
            class="btn primary"
            data-testid="save-unlock-methods"
            disabled={controlsDisabled}
          >
            {ui.saveSettings}
          </button>
        </div>
      </section>

      <section id="keep-awake-section" class="card" aria-labelledby="keep-awake-heading">
        <h2 id="keep-awake-heading">{ui.keepAwakeHeading}</h2>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="keep-awake-enabled"
            checked={draft.keep_awake.enabled}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.keep_awake.enabled = checked;
              });
            }}
          />
          <span>{ui.keepAwakeEnabled}</span>
        </label>

        <div class="field">
          <label for="keep-display-select">{ui.keepDisplayOnLabel}</label>
          <select
            id="keep-display-select"
            data-testid="keep-display-on"
            value={draft.keep_awake.keep_display_on}
            disabled={controlsDisabled}
            onchange={onKeepDisplayChange}
          >
            <option value="auto">{ui.triAuto}</option>
            <option value="always">{ui.triAlways}</option>
            <option value="never">{ui.triNever}</option>
          </select>
        </div>

        <div class="field">
          <label for="battery-floor-input">
            {ui.batteryFloorLabel}:
            <span class="range-value" data-testid="battery-floor-value">
              {draft.keep_awake.battery_floor_percent}%
            </span>
          </label>
          <input
            id="battery-floor-input"
            type="range"
            min="5"
            max="50"
            step="1"
            data-testid="battery-floor"
            value={draft.keep_awake.battery_floor_percent}
            disabled={controlsDisabled}
            oninput={(event) => {
              const val = Number((event.currentTarget as HTMLInputElement).value);
              updateDraft((s) => {
                s.keep_awake.battery_floor_percent = val;
              });
            }}
          />
        </div>

        <div class="field">
          <label for="heat-check-select">{ui.heatCheckLabel}</label>
          <select
            id="heat-check-select"
            data-testid="heat-check"
            value={draft.keep_awake.heat_check}
            disabled={controlsDisabled}
            onchange={onHeatCheckChange}
          >
            <option value="auto">{ui.heatCheckAuto}</option>
            <option value="off">{ui.heatCheckOff}</option>
          </select>
        </div>

        <div class="thermal-box" data-testid="heat-sources">
          <h3>{ui.heatSourcesHeading}</h3>
          {#if view.thermalSources.length > 0}
            <ul>
              {#each view.thermalSources as source}
                <li>{source}</li>
              {/each}
            </ul>
          {:else}
            <p class="hint">{bridge.kind === "fake" ? ui.heatNoSensors : ui.sensorUnknown}</p>
          {/if}
        </div>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="keep-online"
            checked={draft.network.keep_online}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.network.keep_online = checked;
              });
            }}
          />
          <span>{ui.keepOnlineLabel}</span>
        </label>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="notify-on-drop"
            checked={draft.network.notify_on_drop}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.network.notify_on_drop = checked;
              });
            }}
          />
          <span>{ui.notifyOnDropLabel}</span>
        </label>
      </section>

      <section id="pause-section" class="card" aria-labelledby="pause-heading">
        <h2 id="pause-heading">{ui.pauseHeading}</h2>
        <p class="hint">{ui.pauseIntro}</p>

        <label class="checkbox-row">
          <input
            type="checkbox"
            data-testid="pause-enabled"
            checked={draft.pause.enabled}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              updateDraft((s) => {
                s.pause.enabled = checked;
              });
            }}
          />
          <span>{ui.pauseEnabledLabel}</span>
        </label>

        {#if bridge.kind === "tauri" && !view.runningApps.length}<p class="hint">{ui.appsUnknown}</p>{/if}
        <ul class="method-list" data-testid="pause-picker-list">
          {#each view.runningApps as app (app.path)}
            {@const selected = draft.pause.apps.some((entry) => entry.path === app.path)}
            {@const mode = draft.pause.apps.find((entry) => entry.path === app.path)?.mode ?? "efficiency"}
            <li class="method-row" data-testid={`pause-app-${app.name.toLowerCase().replace(/\s+/g, "-")}`}>
              {#if app.suggested}
                <label class="checkbox-row">
                  <input
                    type="checkbox"
                    data-testid={`pause-toggle-${app.name.toLowerCase().replace(/\s+/g, "-")}`}
                    checked={selected}
                    disabled={controlsDisabled}
                    onchange={(event) => {
                      togglePauseApp(app.path, (event.currentTarget as HTMLInputElement).checked);
                    }}
                  />
                  <span>{app.name}</span>
                </label>
                {#if selected}
                  <div class="method-actions">
                    <select
                      aria-label={`Pause mode for ${app.name}`}
                      data-testid={`pause-mode-${app.name.toLowerCase().replace(/\s+/g, "-")}`}
                      value={mode}
                      disabled={controlsDisabled}
                      onchange={(event) => {
                        const val = (event.currentTarget as HTMLSelectElement).value as
                          | "efficiency"
                          | "suspend";
                        setPauseAppMode(app.path, val);
                      }}
                    >
                      <option value="efficiency">{ui.pauseModeEfficiency}</option>
                      <option value="suspend">{ui.pauseModeSuspend}</option>
                    </select>
                  </div>
                {/if}
              {:else}
                <span data-testid={`pause-unpausable-${app.name.toLowerCase().replace(/\s+/g, "-")}`}>
                  {app.name} — {ui.pauseUnpausableLabel}: {app.skipReason}
                </span>
              {/if}
            </li>
          {/each}
        </ul>

        {#if draft.pause.apps.some((app) => app.mode === "suspend")}
          <p class="banner notice-banner" data-testid="pause-suspend-warning" role="note">
            {ui.pauseSuspendWarning}
          </p>
        {/if}

        <div class="actions">
          <button
            type="submit"
            class="btn primary"
            data-testid="save-pause-settings"
            disabled={controlsDisabled}
          >
            {ui.saveSettings}
          </button>
        </div>
      </section>

      <section id="hardening-section" class="card" aria-labelledby="hardening-heading">
        <h2 id="hardening-heading">{ui.hardeningHeading}</h2>
        <p class="hint">{ui.hardeningIntro}</p>

        <details class="disclosure" data-testid="hardening-disclosure">
          <summary data-testid="hardening-summary">{ui.hardeningDisclosure}</summary>
          <div class="disclosure-body">
            <label class="checkbox-row">
              <input
                type="checkbox"
                data-testid="harden-touch-pen"
                checked={draft.hardening.disable_touch_pen}
                disabled={controlsDisabled}
                onchange={(event) => {
                  const checked = (event.currentTarget as HTMLInputElement).checked;
                  updateDraft((s) => {
                    s.hardening.disable_touch_pen = checked;
                  });
                }}
              />
              <span>{ui.hardenTouchPen}</span>
            </label>

            <label class="checkbox-row">
              <input
                type="checkbox"
                data-testid="harden-gamepads"
                checked={draft.hardening.disable_game_controllers}
                disabled={controlsDisabled}
                onchange={(event) => {
                  const checked = (event.currentTarget as HTMLInputElement).checked;
                  updateDraft((s) => {
                    s.hardening.disable_game_controllers = checked;
                  });
                }}
              />
              <span>{ui.hardenGamepads}</span>
            </label>

            <label class="checkbox-row">
              <input
                type="checkbox"
                data-testid="harden-uac"
                checked={draft.hardening.uac_require_credentials}
                disabled={controlsDisabled}
                onchange={(event) => {
                  const checked = (event.currentTarget as HTMLInputElement).checked;
                  updateDraft((s) => {
                    s.hardening.uac_require_credentials = checked;
                  });
                }}
              />
              <span>{ui.hardenUac}</span>
            </label>

            <label class="checkbox-row">
              <input
                type="checkbox"
                data-testid="harden-notifications"
                checked={draft.hardening.suppress_notifications}
                disabled={controlsDisabled}
                onchange={(event) => {
                  const checked = (event.currentTarget as HTMLInputElement).checked;
                  updateDraft((s) => {
                    s.hardening.suppress_notifications = checked;
                  });
                }}
              />
              <span>{ui.hardenNotifications}</span>
            </label>

            <label class="checkbox-row">
              <input
                type="checkbox"
                data-testid="harden-accessibility"
                checked={draft.hardening.stop_accessibility_input}
                disabled={controlsDisabled}
                onchange={(event) => {
                  const checked = (event.currentTarget as HTMLInputElement).checked;
                  updateDraft((s) => {
                    s.hardening.stop_accessibility_input = checked;
                  });
                }}
              />
              <span>{ui.hardenAccessibility}</span>
            </label>

            <div class="field">
              <label for="power-button-select">{ui.hardenPowerButton}</label>
              <select
                id="power-button-select"
                data-testid="harden-power-button"
                value={draft.hardening.power_button}
                disabled={controlsDisabled}
                onchange={onPowerButtonChange}
              >
                <option value="do_nothing">{ui.powerButtonDoNothing}</option>
                <option value="default">{ui.powerButtonDefault}</option>
              </select>
            </div>
          </div>
        </details>
      </section>
    </form>

    <section
      id="updates-section"
      class="card updates"
      data-testid="updates-section"
      aria-labelledby="updates-heading"
    >
      <h2 id="updates-heading">{ui.updatesHeading}</h2>
      <dl class="status-grid">
        <div>
          <dt>{ui.updateCurrentVersionLabel}</dt>
          <dd data-testid="update-current-version">{view.update.currentVersion}</dd>
        </div>
        {#if view.update.lastCheckedUtcMs !== null}
          <div>
            <dt>{ui.updateLastCheckedLabel}</dt>
            <dd data-testid="update-last-checked">
              {formatLocalClock(view.update.lastCheckedUtcMs)}
            </dd>
          </div>
        {/if}
      </dl>
      <div class="field">
        <label for="update-channel-select">{ui.updateChannelLabel}</label>
        <select
          id="update-channel-select"
          data-testid="update-channel"
          value={view.update.channel}
          disabled={controlsDisabled}
          onchange={changeChannel}
        >
          <option value="stable">{ui.channelStable}</option>
          <option value="dev">{ui.channelDev}</option>
        </select>
      </div>

      <label class="checkbox-row">
        <input
          type="checkbox"
          data-testid="update-auto-check"
          checked={view.update.autoCheck}
          disabled={controlsDisabled}
          onchange={changeAutoCheck}
        />
        <span>{ui.updateAutoCheckLabel}</span>
      </label>

      <div class="actions">
        <button
          type="button"
          class="btn"
          data-testid="check-updates"
          disabled={controlsDisabled || view.update.status === "checking" || view.update.status === "installing"}
          onclick={checkUpdates}
        >
          {view.update.status === "checking" ? ui.updateChecking : ui.checkForUpdates}
        </button>
      </div>

      {#if view.update.status === "available" || view.update.status === "downgrade"}
        <div class="update-box" data-testid="update-prompt" role="status">
          <p data-testid="update-heading">{ui.updateAvailable}</p>
          <p data-testid="update-version">{view.update.availableVersion}</p>
          {#if view.update.publishedAt}
            <p class="hint" data-testid="update-published">
              {ui.updatePublishedLabel}: {view.update.publishedAt}
            </p>
          {/if}
          <p data-testid="update-notes">{view.update.notes}</p>
          {#if view.update.isDowngrade}
            <label class="checkbox-row">
              <input
                type="checkbox"
                data-testid="confirm-downgrade"
                bind:checked={confirmDowngrade}
                disabled={controlsDisabled}
              />
              <span>{ui.confirmDowngrade}</span>
            </label>
          {/if}
          <button
            type="button"
            class="btn primary"
            data-testid="install-update"
            disabled={controlsDisabled || (view.update.isDowngrade && !confirmDowngrade)}
            onclick={installUpdate}
          >
            {ui.installUpdate}
          </button>
        </div>
      {:else if view.update.status === "up-to-date"}
        <p data-testid="update-status">{ui.updateUpToDate}</p>
      {:else if view.update.status === "installing"}
        <p data-testid="update-status">{ui.updateInstalling}</p>
      {:else if view.update.status === "error" && view.update.error}
        <p class="field-error" data-testid="update-status" role="alert">{view.update.error}</p>
      {/if}
    </section>

    <section
      id="about-section"
      class="card about-service"
      data-testid="about-service"
      aria-labelledby="about-service-heading"
    >
      <h2 id="about-service-heading">{serviceTransparency.title}</h2>
      <p>{serviceTransparency.intro}</p>
      <p class="fail-closed">{serviceTransparency.failClosed}</p>
      {#each serviceTransparency.sections as section (section.id)}
        <article data-testid={`about-section-${section.id}`}>
          <h3>{section.heading}</h3>
          <p>{section.body}</p>
          {#if section.items.length > 0}
            <ul>
              {#each section.items as item}
                <li>{item}</li>
              {/each}
            </ul>
          {/if}
        </article>
      {/each}
    </section>
  </main>
</div>

<style>
  :global(:root) {
    color-scheme: light dark;
    --bg-mica: #f3f5f9;
    --bg-sidebar: rgba(255, 255, 255, 0.78);
    --bg-card: rgba(255, 255, 255, 0.92);
    --bg-subtle: #e9edf5;
    --border: #cdd4e0;
    --text-primary: #141821;
    --text-secondary: #434c5e;
    --accent: #005a9e;
    --accent-hover: #004578;
    --accent-fg: #ffffff;
    --danger-bg: #fdecec;
    --danger-border: #b42318;
    --danger-text: #7a1710;
    --notice-bg: #edf4fc;
    --notice-border: #005a9e;
    --notice-text: #0f2c4d;
    --focus-ring: #005a9e;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --bg-mica: #181c24;
      --bg-sidebar: rgba(30, 35, 46, 0.84);
      --bg-card: rgba(34, 40, 52, 0.92);
      --bg-subtle: #252c3a;
      --border: #3d475c;
      --text-primary: #f2f5fa;
      --text-secondary: #c0cadb;
      --accent: #0f6cbd;
      --accent-hover: #115ea3;
      --accent-fg: #ffffff;
      --danger-bg: #3b171b;
      --danger-border: #f07178;
      --danger-text: #ffd6d9;
      --notice-bg: #172a40;
      --notice-border: #66b8ff;
      --notice-text: #dceeff;
      --focus-ring: #66b8ff;
    }
  }

  :global(body) {
    margin: 0;
    background: var(--bg-mica);
    color: var(--text-primary);
    font-family: "Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif;
    line-height: 1.5;
  }

  .skip-link {
    position: absolute;
    left: -9999px;
    top: 0.5rem;
    padding: 0.5rem 1rem;
    background: var(--accent);
    color: var(--accent-fg);
    border-radius: 6px;
    text-decoration: none;
    z-index: 100;
  }

  .skip-link:focus {
    left: 0.75rem;
  }

  .shell {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    min-height: 100vh;
  }

  @media (max-width: 720px) {
    .shell {
      grid-template-columns: 1fr;
    }
  }

  .sidebar {
    background: var(--bg-sidebar);
    backdrop-filter: blur(20px);
    border-right: 1px solid var(--border);
    padding: 1.5rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 1.25rem;
  }

  .brand h1 {
    margin: 0 0 0.5rem;
    font-size: 1.375rem;
    font-weight: 600;
  }

  .status-pill,
  .service-pill {
    margin: 0.25rem 0;
    font-size: 0.875rem;
    color: var(--text-secondary);
  }

  nav ul {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  nav a {
    display: block;
    padding: 0.5rem 0.75rem;
    border-radius: 6px;
    color: var(--text-primary);
    text-decoration: none;
    font-weight: 500;
    transition: background-color 120ms ease;
  }

  nav a:hover {
    background: var(--bg-subtle);
  }

  main {
    padding: 1.5rem;
    max-width: 820px;
    display: flex;
    flex-direction: column;
    gap: 1rem;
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
