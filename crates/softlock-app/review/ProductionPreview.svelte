<script lang="ts">
  import product from "../src/strings/product-name.json";
  import {
    AppShell,
    HomeView,
    SettingsLayout,
    AboutView,
    UI_ROUTES,
    type UiRoute,
    type AvailabilityState,
    type HomeViewModel,
    type SettingsViewModel,
    type AboutViewModel,
    type StatusSummary,
  } from "../src/ui";

  let shell: AppShell<UiRoute>;
  let route = $state<UiRoute>("Home");
  let mode = $state<AvailabilityState>("ready");
  let previewDataMode = $state<"localized" | "absent">("localized");
  let dirty = $state(false);
  let notice = $state("");

  function navigateSecondary(next: UiRoute) {
    route = next;
    notice = "";
    void shell?.focusHeading();
  }

  let displayMode = $state<"Opaque" | "Dimmed" | "See-through">("Opaque");
  let backgroundColor = $state("#0f1726");
  let textColor = $state("#ffffff");
  let textOpacity = $state(100);
  let dimming = $state(50);
  let showClock = $state(true);
  let clock24Hour = $state(false);
  let showDate = $state(true);
  let showHint = $state(true);
  let publicMessage = $state("");
  let preferredMethod = $state("Windows Hello");
  let keepAwake = $state(true);
  let displayPower = $state("Auto");
  let notifyOnNetworkDrop = $state(false);
  let lockChord = $state("Ctrl + Alt + Shift + L");
  let channel = $state("Stable");
  let autoCheck = $state(true);

  const statusByMode: Record<AvailabilityState, StatusSummary> = {
    ready: {
      state: "ready",
      label: "Ready",
      tone: "accent",
      headline: `Desktop ready for ${product.productName}`,
      detail: "Trusted software continues running while physical input is blocked.",
    },
    loading: {
      state: "loading",
      label: "Checking service…",
      tone: "accent",
      headline: "Checking background service",
      detail: "Waiting for the local service to report its current status.",
    },
    unknown: {
      state: "unknown",
      label: "Protection unknown",
      tone: "warn",
      headline: "Service status unavailable",
      detail: "Cannot confirm protection state. Stay at the computer or open Recovery steps.",
    },
    locked: {
      state: "locked",
      label: "Protected",
      tone: "good",
      headline: `${product.productName} is active`,
      detail: "Physical input is blocked on all monitors.",
    },
    conflict: {
      state: "conflict",
      label: "Configuration conflict",
      tone: "warn",
      headline: "Settings changed outside this window",
      detail: "Review incoming changes before starting protection or saving.",
    },
    error: {
      state: "error",
      label: "Action failed",
      tone: "bad",
      headline: "Unable to complete the last request",
      detail: "Your draft settings were preserved. Check recovery guidance below.",
    },
  };

  let status = $derived(statusByMode[mode]);
  let editable = $derived(mode === "ready" || mode === "error");

  let homeModel = $derived<HomeViewModel>({
    status,
    appearance: { displayMode, backgroundColor, textColor },
    canStart: mode === "ready" && !dirty,
    startBlockedReason:
      mode !== "ready"
        ? status.detail
        : dirty
          ? "Apply or discard unsaved changes before starting."
          : undefined,
    canDefaultOsLock: mode === "ready" || mode === "locked",
    hasConflict: mode === "conflict",
    secondaryRoute: mode === "ready" ? "Readiness" : "Recovery",
    secondaryLabel: mode === "ready" ? "Review readiness" : "Recovery steps",
  });

  let settingsModel = $derived<SettingsViewModel>({
    status,
    editable,
    dirty,
    notice,
    noticeTone: mode === "error" ? "bad" : "accent",
    errorMessage: mode === "error" ? "The service rejected the last save request." : undefined,
    readinessBefore:
      mode === "loading"
        ? []
        : [
            {
              label: "Service response",
              value: mode === "ready" ? "Connected" : "Unverified",
              tone: mode === "ready" ? "good" : "warn",
            },
            {
              label: "Return method",
              value: mode === "ready" ? `${preferredMethod} available` : "Unverified",
            },
            {
              label: "Input and displays",
              value: mode === "ready" ? "Ready to lock" : "Unverified",
            },
          ],
    readinessDuring:
      mode === "loading"
        ? []
        : [
            {
              label: "Input restrictions and display coverage",
              value: mode === "locked" ? "Active" : "Checked during startup",
            },
            {
              label: "Disk encryption",
              value: "Untested",
            },
          ],
    lockScreen: {
      displayMode,
      backgroundColor,
      textColor,
      textOpacity,
      dimming,
      showClock,
      clock24Hour,
      showDate,
      showHint,
      publicMessage,
      preferredMethodLabel: mode === "ready" || mode === "locked" ? preferredMethod : null,
      previewLabel: "Preview",
      previewTime12: previewDataMode === "localized" ? "4:45 PM" : undefined,
      previewTime24: previewDataMode === "localized" ? "16:45" : undefined,
      previewDate: previewDataMode === "localized" ? "Wednesday" : undefined,
    },
    unlockMethods: {
      preferredMethod,
      availableMethods: ["Windows Hello", "Windows password", `${product.productName} PIN`],
      pinConfigured: mode === "unknown" ? null : true,
      enrollmentSummary: "Windows enrollment and PIN changes require native verification.",
    },
    session: {
      keepAwake,
      displayPower,
      displayPowerOptions: ["Auto", "Always", "Never"],
      notifyOnNetworkDrop,
      telemetrySummary: "Device readings unavailable",
      pausedAppsSummary: "No paused apps selected",
      hardeningSummary:
        "Device restrictions, prompts, notifications, accessibility and power controls require verified operating system support.",
    },
    shortcuts: {
      lockChord,
      availableChords: ["Ctrl + Alt + Shift + L", "Ctrl + Alt + Shift + K"],
      startInTraySummary: "Managed in local startup preferences",
      takeoverSummary: "Native confirmation required",
    },
    recovery: {
      guidance:
        "Stay at this computer. If Windows locked, sign in through Windows and wait for restoration before leaving.",
      lastServiceResponse: mode === "ready" ? "Healthy" : "Unavailable",
      canRetry: true,
      canExportDiagnostics: true,
    },
    updates: {
      channel,
      availableChannels: ["Stable", "Dev"],
      autoCheck,
      installedVersion: "0.1.11",
      lastChecked: "Not yet checked",
      updateStatusSummary: "Updates are verified with embedded release signing keys.",
      canCheck: mode === "ready",
    },
  });

  let aboutModel = $derived<AboutViewModel>({
    appVersion: "0.1.11",
    serviceVersion: mode === "unknown" ? null : "0.1.11",
    licenseLabel: "Apache 2.0",
  });
</script>

<div class="preview-controls" role="region" aria-label="Harness controls">
  <label>
    State
    <select aria-label="Harness state" bind:value={mode}>
      <option value="ready">ready</option>
      <option value="loading">loading</option>
      <option value="unknown">unknown</option>
      <option value="locked">locked</option>
      <option value="conflict">conflict</option>
      <option value="error">error</option>
    </select>
  </label>
  <label>
    Preview data
    <select aria-label="Preview data" bind:value={previewDataMode}>
      <option value="localized">localized</option>
      <option value="absent">absent</option>
    </select>
  </label>
</div>

<AppShell
  bind:this={shell}
  routes={UI_ROUTES}
  current={route}
  statusLabel={status.label}
  statusTone={status.tone}
  statusLive={mode !== "error"}
  onNavigate={(next) => {
    route = next;
    notice = "";
  }}
>
  {#if route === "Home"}
    <HomeView
      model={homeModel}
      onStart={() => (notice = "Start requested.")}
      onDefaultOsLock={() => (notice = "Default OS Lock requested.")}
      onNavigateSecondary={(next) => navigateSecondary(next)}
      onResolveConflict={() => (mode = "ready")}
    />
  {:else if route === "About"}
    <AboutView model={aboutModel} />
  {:else}
    <SettingsLayout
      {route}
      model={settingsModel}
      onNavigateRecovery={() => navigateSecondary("Recovery")}
      onPatchLockScreen={(patch) => {
        if (patch.displayMode !== undefined) displayMode = patch.displayMode;
        if (patch.backgroundColor !== undefined) backgroundColor = patch.backgroundColor;
        if (patch.textColor !== undefined) textColor = patch.textColor;
        if (patch.textOpacity !== undefined) textOpacity = patch.textOpacity;
        if (patch.dimming !== undefined) dimming = patch.dimming;
        if (patch.showClock !== undefined) showClock = patch.showClock;
        if (patch.clock24Hour !== undefined) clock24Hour = patch.clock24Hour;
        if (patch.showDate !== undefined) showDate = patch.showDate;
        if (patch.showHint !== undefined) showHint = patch.showHint;
        if (patch.publicMessage !== undefined) publicMessage = patch.publicMessage;
        dirty = true;
      }}
      onSelectUnlockMethod={(m) => {
        preferredMethod = m;
        dirty = true;
      }}
      onPatchSession={(patch) => {
        if (patch.keepAwake !== undefined) keepAwake = patch.keepAwake;
        if (patch.displayPower !== undefined) displayPower = patch.displayPower;
        if (patch.notifyOnNetworkDrop !== undefined) notifyOnNetworkDrop = patch.notifyOnNetworkDrop;
        dirty = true;
      }}
      onSelectLockChord={(c) => {
        lockChord = c;
        dirty = true;
      }}
      onPatchUpdates={(patch) => {
        if (patch.channel !== undefined) channel = patch.channel;
        if (patch.autoCheck !== undefined) autoCheck = patch.autoCheck;
        dirty = true;
      }}
      onApply={() => {
        dirty = false;
        notice = "Changes applied.";
      }}
      onDiscard={() => {
        dirty = false;
        notice = "Draft discarded.";
      }}
    />
  {/if}
</AppShell>

<style>
  .preview-controls {
    display: flex;
    gap: 12px;
    padding: 8px 16px;
    background: var(--bg-grouped);
    border-bottom: 1px solid var(--line);
  }
</style>
