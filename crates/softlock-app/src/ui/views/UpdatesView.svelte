<script lang="ts">
  import ui from "../../strings/ui.json";
  import { formatLocalClock, type OwnerView } from "../../ipc/bridge";
  import Button from "../Button.svelte";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";

  let {
    view,
    effectiveAppVersion,
    controlsDisabled,
    confirmDowngrade = $bindable(false),
    onChangeChannel,
    onChangeAutoCheck,
    onCheckUpdates,
    onInstallUpdate,
  }: {
    view: OwnerView;
    effectiveAppVersion: string;
    controlsDisabled: boolean;
    confirmDowngrade: boolean;
    onChangeChannel: (event: Event) => void;
    onChangeAutoCheck: (event: Event) => void;
    onCheckUpdates: () => void;
    onInstallUpdate: () => void;
  } = $props();
</script>

<div class="sl-view-stack">
  <Section
    title={ui.updatesHeading}
    description="Updates are verified before installation and never alter your saved credentials."
  >
    <Row label={ui.updateCurrentVersionLabel}>
      <span class="sl-tabular sl-value" data-testid="update-current-version">
        {effectiveAppVersion}
      </span>
    </Row>
    {#if view.update.lastCheckedUtcMs !== null}
      <Row label={ui.updateLastCheckedLabel}>
        <span class="sl-tabular sl-value" data-testid="update-last-checked">
          {formatLocalClock(view.update.lastCheckedUtcMs)}
        </span>
      </Row>
    {/if}
    <Row label={ui.updateChannelLabel}>
      <select
        id="update-channel-select"
        class="sl-select"
        aria-label={ui.updateChannelLabel}
        data-testid="update-channel"
        value={view.update.channel}
        disabled={controlsDisabled}
        onchange={onChangeChannel}
      >
        <option value="stable">{ui.channelStable}</option>
        <option value="dev">{ui.channelDev}</option>
      </select>
    </Row>
    <Row label={ui.updateAutoCheckLabel}>
      <input
        type="checkbox"
        class="sl-check"
        aria-label={ui.updateAutoCheckLabel}
        data-testid="update-auto-check"
        checked={view.update.autoCheck}
        disabled={controlsDisabled}
        onchange={onChangeAutoCheck}
      />
    </Row>
  </Section>

  <div class="sl-actions-bar">
    <Button
      testId="check-updates"
      disabled={controlsDisabled ||
        view.update.status === "checking" ||
        view.update.status === "installing"}
      onclick={onCheckUpdates}
    >
      {view.update.status === "checking" ? ui.updateChecking : ui.checkForUpdates}
    </Button>
  </div>

  {#if view.update.status === "available" || view.update.status === "downgrade"}
    <div class="sl-update-panel" data-testid="update-prompt" role="status">
      <div class="sl-update-header">
        <strong data-testid="update-heading">{ui.updateAvailable}</strong>
        <span class="sl-tabular sl-update-ver" data-testid="update-version">
          {view.update.availableVersion}
        </span>
      </div>
      {#if view.update.publishedAt}
        <p class="sl-muted" data-testid="update-published">
          {ui.updatePublishedLabel}: {view.update.publishedAt}
        </p>
      {/if}
      <p class="sl-update-notes" data-testid="update-notes">{view.update.notes}</p>
      {#if view.update.isDowngrade}
        <label class="sl-downgrade-check">
          <input
            type="checkbox"
            class="sl-check"
            data-testid="confirm-downgrade"
            bind:checked={confirmDowngrade}
            disabled={controlsDisabled}
          />
          <span>{ui.confirmDowngrade}</span>
        </label>
      {/if}
      <div class="sl-actions-bar">
        <Button
          primary
          testId="install-update"
          disabled={controlsDisabled || (view.update.isDowngrade && !confirmDowngrade)}
          onclick={onInstallUpdate}
        >
          {ui.installUpdate}
        </Button>
      </div>
    </div>
  {:else if view.update.status === "up-to-date"}
    <p class="sl-muted" data-testid="update-status">{ui.updateUpToDate}</p>
  {:else if view.update.status === "installing"}
    <p class="sl-muted" data-testid="update-status">{ui.updateInstalling}</p>
  {:else if view.update.status === "error" && view.update.error}
    <div class="sl-error-row">
      <p class="sl-field-error" data-testid="update-status" role="alert">{view.update.error}</p>
      <Button testId="retry-updates" disabled={controlsDisabled} onclick={onCheckUpdates}>
        {ui.updateRetry}
      </Button>
    </div>
  {/if}
</div>

<style>
  .sl-view-stack {
    display: grid;
    gap: 8px;
  }

  .sl-value {
    font-weight: 500;
    color: var(--label);
  }

  .sl-select {
    color: var(--label);
    background: var(--bg-cell);
    padding: 6px 12px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    min-height: 36px;
    font: inherit;
    max-width: 100%;
  }

  .sl-select:disabled {
    background: var(--bg-grouped);
    color: var(--label-2);
    border-color: var(--line);
  }

  .sl-check {
    accent-color: var(--accent);
    width: 24px;
    height: 24px;
    margin: 0;
    cursor: pointer;
  }

  .sl-error-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 14px;
    margin-top: 8px;
  }

  .sl-actions-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 12px;
  }

  .sl-update-panel {
    margin-top: 12px;
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: var(--radius-display, 6px);
    background: var(--bg-grouped);
    display: grid;
    gap: 8px;
  }

  .sl-update-header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 10px;
    color: var(--label);
  }

  .sl-update-ver {
    font-weight: 600;
    color: var(--accent);
  }

  .sl-update-notes {
    margin: 4px 0;
    color: var(--label);
    line-height: 1.5;
  }

  .sl-downgrade-check {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    color: var(--label);
    cursor: pointer;
  }

  .sl-muted {
    margin: 4px 0 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-field-error {
    margin: 8px 0 0;
    color: var(--bad);
    font-weight: 600;
  }
</style>
