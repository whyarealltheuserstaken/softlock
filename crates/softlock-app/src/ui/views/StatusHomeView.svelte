<script lang="ts">
  import product from "../../strings/product-name.json";
  import ui from "../../strings/ui.json";
  import { formatLocalClock, pinErrorText, type OwnerView } from "../../ipc/bridge";
  import Button from "../Button.svelte";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";
  import Status from "../Status.svelte";
  import type { UiTone } from "../types";

  let {
    view,
    draftDirty,
    controlsDisabled,
    statusUnknown,
    pin = $bindable(""),
    pinSavedMessage,
    revealedPin,
    revealingPin,
    revealPinError,
    autostartEnabled,
    startupPending,
    autostartError,
    onLock,
    onOpenWizard,
    onExportDiagnostics,
    onPinEdit,
    onSavePin,
    onViewPin,
    onToggleAutostart,
  }: {
    view: OwnerView;
    draftDirty: boolean;
    controlsDisabled: boolean;
    statusUnknown: boolean;
    pin: string;
    pinSavedMessage: boolean;
    revealedPin: string | null;
    revealingPin: boolean;
    revealPinError: string | null;
    autostartEnabled: boolean | null;
    startupPending: boolean;
    autostartError: string | null;
    onLock: () => void;
    onOpenWizard: () => void;
    onExportDiagnostics: () => void;
    onPinEdit: () => void;
    onSavePin: () => void;
    onViewPin: () => void;
    onToggleAutostart: (event: Event) => void;
  } = $props();

  // D-58: Always project authoritative effective settings (view.settings.lock), NEVER unsaved draft!
  let effectiveLock = $derived(view.settings.lock);
  let effectiveSettingsReady = $derived(
    view.serviceRunning && !statusUnknown && view.settingsLoaded,
  );

  let displayModeLabel = $derived(
    !view.serviceRunning || statusUnknown
      ? ui.unknownValue
      : !view.settingsLoaded
        ? "Loading"
        : effectiveLock.display === "opaque"
          ? ui.displayOpaque
          : effectiveLock.display === "dimmed"
            ? ui.displayDimmed
            : ui.displayTransparent,
  );

  // D-57: Exhaustive authoritative phase mapping — NEVER label transitional, unknown,
  // or pending-settings states as Ready, and NEVER claim physical coverage from service state alone.
  let phaseMeta = $derived.by((): { label: string; tone: UiTone; sentence: string } => {
    if (!view.serviceRunning || view.state === "Unknown") {
      return {
        label: "Status unknown",
        tone: "warn",
        sentence:
          "Background service status is unavailable. Start or reconnect the service before locking.",
      };
    }
    switch (view.state) {
      case "Unlocked":
        if (!view.settingsLoaded) {
          return {
            label: "Loading settings",
            tone: "accent",
            sentence:
              "Loading current effective settings from the service. Activation is paused until settings are verified.",
          };
        }
        if (view.configOffer) {
          return {
            label: "Pending config offer",
            tone: "warn",
            sentence:
              "Review and apply or keep the pending configuration change before starting protection.",
          };
        }
        if (draftDirty) {
          return {
            label: "Unsaved changes",
            tone: "warn",
            sentence: `You have unsaved settings changes. Apply or discard them before locking. Currently effective: ${displayModeLabel} cover with shortcut ${effectiveLock.hotkey}.`,
          };
        }
        return {
          label: "Ready",
          tone: "accent",
          sentence: `Ready with shortcut ${effectiveLock.hotkey} (${displayModeLabel} cover) while compatible background software continues running.`,
        };
      case "Locked":
        return {
          label: "Lock reported",
          tone: "good",
          sentence: `The service reports ${product.productName} is active while your signed-in desktop remains running.`,
        };
      case "Arming":
        return {
          label: "Arming",
          tone: "accent",
          sentence: `Starting ${product.productName}. Controls are paused until activation completes.`,
        };
      case "Unlocking":
        return {
          label: "Unlocking",
          tone: "accent",
          sentence: "Verifying return credentials. Controls are paused until unlock completes.",
        };
      case "FailingClosed":
        return {
          label: "Switching to Windows lock",
          tone: "warn",
          sentence: `${product.productName} is falling back to the standard Windows lock screen.`,
        };
      case "OsLocked":
        return {
          label: "Windows lock active",
          tone: "warn",
          sentence: "The standard Windows lock screen is active.",
        };
      case "Recovering":
        return {
          label: "Recovering",
          tone: "warn",
          sentence:
            "Restoring desktop state after a protection transition. Controls are paused until recovery completes.",
        };
      default:
        return {
          label: "Status unknown",
          tone: "warn",
          sentence:
            "Protection state is not recognized. Controls are paused until a verified idle state is reported.",
        };
    }
  });

  let lockDisabled = $derived(
    controlsDisabled ||
      draftDirty ||
      view.state !== "Unlocked" ||
      !view.settingsLoaded ||
      view.configOffer,
  );
</script>

<div class="sl-home-view">
  <div class="sl-home-hero">
    <div class="sl-home-lead">
      <div class="sl-home-title-row">
        <h2 id="status-heading">{ui.statusHeading}</h2>
        <Status live={false} label={phaseMeta.label} tone={phaseMeta.tone} />
      </div>
      <p class="sl-home-sentence">{phaseMeta.sentence}</p>
    </div>

    <div class="sl-home-actions">
      <Button primary disabled={lockDisabled} testId="lock" onclick={onLock}>
        {ui.lock}
      </Button>
      <Button testId="open-wizard" onclick={onOpenWizard}>
        {ui.runWizardButton}
      </Button>
      <Button testId="export-diagnostics" onclick={onExportDiagnostics}>
        {ui.exportDiagnosticsButton}
      </Button>
    </div>

    {#if view.diagnosticsPath}
      <p class="sl-save-confirm" role="status" data-testid="diagnostics-status">
        {ui.exportDiagnosticsDone.replace("{path}", view.diagnosticsPath)}
      </p>
    {/if}
  </div>

  <div class="sl-paired-views">
    <section class="sl-paired-card" aria-label="At the desk visibility">
      <h3>At the desk</h3>
      <div
        class="sl-scene"
        style:background={effectiveSettingsReady && effectiveLock.display === "opaque"
          ? effectiveLock.background_color
          : "var(--scene-bg)"}
      >
        <strong class="sl-scene-plate">{displayModeLabel}</strong>
      </div>
      <p>
        {#if !view.serviceRunning || statusUnknown}
          Effective lock-screen cover settings are unavailable while the service is disconnected.
        {:else if !view.settingsLoaded}
          Loading effective lock-screen cover settings from the service.
        {:else if effectiveLock.display === "opaque"}
          Effective cover is opaque; desktop windows are hidden behind the cover when active.
        {:else}
          Effective cover lets people nearby see desktop content when active.
        {/if}
      </p>
    </section>

    <section class="sl-paired-card" aria-label="Compatible software continuity">
      <h3>Compatible software</h3>
      <div class="sl-workspace" aria-hidden="true">
        <svg viewBox="0 0 280 126" width="100%">
          <rect x="20" y="12" width="240" height="104" rx="4" fill="#ffffff" />
          <path d="M20 30H260 M74 30V116" stroke="#b3c2dc" />
          <path
            d="M33 48h28m-28 12h18m-18 12h20M88 46h88m-88 10h120"
            stroke="#7990ac"
            stroke-width="4"
          />
          <path
            d="M88 100l32-24 32 13 32-20 24 9 32-11"
            fill="none"
            stroke="#164fa1"
            stroke-width="4"
          />
        </svg>
      </div>
      <p>
        Your signed-in desktop stays available to trusted software. Capture and control vary by
        tool; verify before stepping away.
      </p>
    </section>
  </div>

  <Section title="Readiness and service">
    <Row label={ui.serviceVersionLabel}>
      <span class="sl-tabular sl-value" data-testid="service-version">
        {view.serviceVersion ?? ui.unknownValue}
      </span>
    </Row>
    <Row label={ui.lastSelfCheckLabel}>
      <span class="sl-tabular sl-value" data-testid="last-self-check">
        {view.lastSelfCheckUtcMs !== null
          ? formatLocalClock(view.lastSelfCheckUtcMs)
          : ui.neverChecked}
      </span>
    </Row>
    <Row label={ui.autostartLabel} description={ui.autostartHint}>
      <input
        type="checkbox"
        class="sl-check"
        aria-label={ui.autostartLabel}
        data-testid="autostart-toggle"
        checked={autostartEnabled === true}
        indeterminate={autostartEnabled === null}
        disabled={controlsDisabled || startupPending || autostartEnabled === null}
        onchange={onToggleAutostart}
      />
    </Row>
    {#if autostartError}
      <p class="sl-field-error" role="alert">{autostartError}</p>
    {/if}
  </Section>

  <Section
    title={ui.pinLabel}
    description="Used to unlock when Windows Hello is unavailable or skipped."
  >
    <form
      class="sl-pin-form"
      onsubmit={(event) => {
        event.preventDefault();
        onSavePin();
      }}
    >
      <Row label={ui.pinLabel} description="Enter at least 6 characters to set or update your PIN.">
        <input
          id="pin-input"
          class="sl-input"
          aria-label={ui.pinLabel}
          data-testid="pin"
          type="password"
          bind:value={pin} oninput={onPinEdit}
          autocomplete="off"
          disabled={controlsDisabled}
        />
      </Row>

      {#if pinErrorText(view.fieldError)}
        <p class="sl-field-error" data-testid="pin-error" role="alert">
          {pinErrorText(view.fieldError)}
        </p>
      {:else if pinSavedMessage}
        <p class="sl-save-confirm" data-testid="pin-saved" role="status">
          {ui.settingsSaved}
        </p>
      {/if}

      <div class="sl-pin-actions">
        <Button type="submit" disabled={controlsDisabled} testId="set-pin">
          {ui.setPin}
        </Button>
        <Button disabled={controlsDisabled || revealingPin} testId="view-pin" onclick={onViewPin}>
          {revealedPin ? ui.hidePin : ui.viewPin}
        </Button>
      </div>

      {#if revealingPin}
        <p class="sl-muted" role="status">{ui.viewingPinPrompt}</p>
      {/if}
      {#if revealedPin !== null}
        <div class="sl-revealed-pin" data-testid="revealed-pin">
          <span class="sl-muted">{ui.revealedPinLabel}</span>
          <code class="sl-revealed-pin-value">{revealedPin}</code>
        </div>
      {/if}
      {#if revealPinError}
        <p class="sl-field-error" data-testid="reveal-pin-error" role="alert">{revealPinError}</p>
      {/if}
    </form>
  </Section>
</div>

<style>
  .sl-home-view {
    display: grid;
    gap: 12px;
  }

  .sl-home-hero {
    display: grid;
    gap: 14px;
  }

  .sl-home-title-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }

  .sl-home-title-row h2 {
    margin: 0;
    font-size: var(--text-section, 1.125rem);
    font-weight: 600;
    color: var(--label);
  }

  .sl-home-sentence {
    margin: 6px 0 0;
    color: var(--label-2);
    max-width: 68ch;
    line-height: 1.5;
  }

  .sl-home-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .sl-paired-views {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
    margin: 12px 0 8px;
  }

  .sl-paired-card h3 {
    margin: 0 0 8px;
    font-size: 0.9375rem;
    font-weight: 600;
    color: var(--label);
  }

  .sl-paired-card p {
    margin: 8px 0 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
    line-height: 1.45;
  }

  .sl-scene,
  .sl-workspace {
    height: clamp(132px, 12vw, 176px);
    display: grid;
    place-items: center;
    border-radius: var(--radius-display, 6px);
    padding: 12px;
    border: 1px solid var(--line);
    overflow: hidden;
  }

  .sl-scene {
    background: var(--scene-bg, #101d31);
    color: var(--scene-fg, #ffffff);
    text-align: center;
  }

  .sl-scene-plate {
    background: #101d31;
    color: #ffffff;
    padding: 6px 14px;
    border-radius: var(--radius-control, 5px);
    font-size: 0.9375rem;
  }

  .sl-workspace {
    background: var(--workspace-bg, #c5dcfa);
  }

  .sl-workspace svg {
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  .sl-value {
    font-weight: 500;
    color: var(--label);
  }

  .sl-check {
    accent-color: var(--accent);
    width: 22px;
    height: 22px;
    margin: 0;
    cursor: pointer;
  }

  .sl-input {
    width: 240px;
    max-width: 100%;
    color: var(--label);
    background: var(--bg-cell);
    padding: 6px 12px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    min-height: 36px;
    font: inherit;
  }

  .sl-input:disabled {
    background: var(--bg-grouped);
    color: var(--label-2);
    border-color: var(--line);
  }

  .sl-pin-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 12px;
  }

  .sl-revealed-pin {
    margin-top: 10px;
    padding: 10px 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-control, 5px);
    background: var(--bg-grouped);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .sl-revealed-pin-value {
    font-family: var(--font-mono);
    font-size: 1rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--label);
  }

  .sl-save-confirm {
    margin: 8px 0 0;
    color: var(--good);
    font-weight: 600;
  }

  .sl-field-error {
    margin: 8px 0 0;
    color: var(--bad);
    font-weight: 600;
  }

  .sl-muted {
    margin: 6px 0 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  @media (max-width: 560px) {
    .sl-paired-views {
      grid-template-columns: 1fr;
    }
  }
</style>
