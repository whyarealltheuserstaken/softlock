<script lang="ts">
  import Banner from "../Banner.svelte";
  import Button from "../Button.svelte";
  import DraftBar from "../DraftBar.svelte";
  import Field from "../Field.svelte";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";
  import Status from "../Status.svelte";
  import type {
    LockScreenAppearanceModel,
    SettingsViewModel,
    UiRoute,
  } from "../types";

  export type SettingsRoute = Exclude<UiRoute, "Home" | "About">;

  let {
    route,
    model,
    onPreview,
    onSetPin,
    onViewPin,
    onRetry,
    onExportDiagnostics,
    onCheckUpdates,
    onNavigateRecovery,
    onApply,
    onDiscard,
    onPatchLockScreen,
    onSelectUnlockMethod,
    onPatchSession,
    onSelectLockChord,
    onPatchUpdates,
  }: {
    route: SettingsRoute;
    model: SettingsViewModel;
    onPreview?: () => void;
    onSetPin?: () => void;
    onViewPin?: () => void;
    onRetry?: () => void;
    onExportDiagnostics?: () => void;
    onCheckUpdates?: () => void;
    onNavigateRecovery?: () => void;
    onApply?: () => void;
    onDiscard?: () => void;
    onPatchLockScreen?: (patch: Partial<LockScreenAppearanceModel>) => void;
    onSelectUnlockMethod?: (method: string) => void;
    onPatchSession?: (patch: Partial<SettingsViewModel["session"]>) => void;
    onSelectLockChord?: (chord: string) => void;
    onPatchUpdates?: (patch: Partial<Pick<SettingsViewModel["updates"], "channel" | "autoCheck">>) => void;
  } = $props();

  let ls = $derived(model.lockScreen);
  let editable = $derived(model.editable);
  let previewTimeText = $derived(
    ls.showClock ? (ls.clock24Hour ? ls.previewTime24 ?? "" : ls.previewTime12 ?? "") : "",
  );
  let previewDateText = $derived(ls.showDate ? (ls.previewDate ?? "") : "");
  let previewHeaderLine = $derived(
    [previewTimeText, previewDateText].filter(Boolean).join(" · "),
  );
  let previewReturnText = $derived(
    ls.preferredMethodLabel ? `Return with ${ls.preferredMethodLabel}` : "Return method unverified",
  );
</script>

<div class="sl-settings">
  {#if !editable}
    <Banner
      tone={model.status.state === "error" ? "bad" : "warn"}
      title="Editing paused"
      message={model.status.detail}
      assertive={model.status.state === "error"}
    />
  {/if}

  {#if model.errorMessage}
    <Banner
      tone="bad"
      title="Operation failed"
      message={model.errorMessage}
      assertive
    />
  {/if}

  {#if route === "Readiness"}
    <Section title="Before starting">
      {#if model.readinessBefore.length === 0}
        <p class="sl-empty">No readiness checks reported yet.</p>
      {:else}
        {#each model.readinessBefore as item}
          <Row label={item.label} description={item.description}>
            {#if item.tone}
              <Status label={item.value} tone={item.tone} />
            {:else}
              <span>{item.value}</span>
            {/if}
          </Row>
        {/each}
      {/if}
    </Section>

    <Section title="During protection">
      {#if model.readinessDuring.length === 0}
        <p class="sl-empty">No active protection checks reported yet.</p>
      {:else}
        {#each model.readinessDuring as item}
          <Row label={item.label} description={item.description}>
            {#if item.tone}
              <Status label={item.value} tone={item.tone} />
            {:else}
              <span>{item.value}</span>
            {/if}
          </Row>
        {/each}
      {/if}
    </Section>

    {#if onNavigateRecovery}
      <div class="sl-actions-row">
        <Button onclick={onNavigateRecovery}>Recovery steps</Button>
      </div>
    {/if}
  {:else if route === "Lock screen"}
    <div
      class="sl-preview-box"
      data-testid="lock-screen-preview"
      style:background={ls.displayMode === "Opaque"
        ? ls.backgroundColor
        : "hsl(214 30% " + (ls.displayMode === "Dimmed" ? 90 - ls.dimming * 0.8 : 90) + "%)"}
    >
      <span class="sl-preview-tag">{ls.previewLabel ?? "Preview"}</span>
      <div class="sl-preview-copy" style:color={ls.textColor} style:opacity={ls.textOpacity / 100}>
        {#if previewHeaderLine}
          <div class="sl-tabular" data-testid="preview-clock-date">{previewHeaderLine}</div>
        {/if}
        {#if ls.publicMessage}
          <div class="sl-preview-msg">{ls.publicMessage}</div>
        {/if}
      </div>
      <strong class="sl-preview-plate" data-testid="preview-return-method">{previewReturnText}</strong>
    </div>

    {#if onPreview}
      <div class="sl-actions-row">
        <Button disabled={!editable} onclick={onPreview}>Preview for 10 seconds</Button>
      </div>
    {/if}

    <Section title="Visibility and layout">
      <Row label="Desktop visibility">
        <select
          class="sl-select"
          aria-label="Desktop visibility"
          disabled={!editable}
          value={ls.displayMode}
          onchange={(e) =>
            onPatchLockScreen?.({
              displayMode: e.currentTarget.value as LockScreenAppearanceModel["displayMode"],
            })}
        >
          <option value="Opaque">Opaque</option>
          <option value="Dimmed">Dimmed</option>
          <option value="See-through">See-through</option>
        </select>
      </Row>

      {#if ls.displayMode !== "Opaque"}
        <p class="sl-note">
          People nearby may see desktop content while physical input is blocked.
        </p>
      {/if}

      <Row label="Colors">
        <div class="sl-choice-group" role="group" aria-label="Colors">
          <label class="sl-choice">
            <input
              type="color"
              class="sl-color"
              disabled={!editable}
              value={ls.backgroundColor}
              oninput={(e) => onPatchLockScreen?.({ backgroundColor: e.currentTarget.value })}
            />
            <span>Background</span>
          </label>
          <label class="sl-choice">
            <input
              type="color"
              class="sl-color"
              disabled={!editable}
              value={ls.textColor}
              oninput={(e) => onPatchLockScreen?.({ textColor: e.currentTarget.value })}
            />
            <span>Text</span>
          </label>
        </div>
      </Row>

      <Row label={`Text opacity · ${ls.textOpacity}%`}>
        <input
          type="range"
          class="sl-range"
          aria-label="Text opacity"
          disabled={!editable}
          min="30"
          max="100"
          value={ls.textOpacity}
          oninput={(e) => onPatchLockScreen?.({ textOpacity: Number(e.currentTarget.value) })}
        />
      </Row>

      {#if ls.displayMode === "Dimmed"}
        <Row label={`Dimming · ${ls.dimming}%`}>
          <input
            type="range"
            class="sl-range"
            aria-label="Dimming"
            disabled={!editable}
            min="10"
            max="90"
            value={ls.dimming}
            oninput={(e) => onPatchLockScreen?.({ dimming: Number(e.currentTarget.value) })}
          />
        </Row>
      {/if}

      <Row label="Time and date">
        <div class="sl-choice-group" role="group" aria-label="Time and date">
          <label class="sl-choice">
            <input
              type="checkbox"
              class="sl-check"
              disabled={!editable}
              checked={ls.showClock}
              onchange={(e) => onPatchLockScreen?.({ showClock: e.currentTarget.checked })}
            />
            <span>Clock</span>
          </label>
          <label class="sl-choice">
            <input
              type="checkbox"
              class="sl-check"
              disabled={!editable || !ls.showClock}
              checked={ls.clock24Hour}
              onchange={(e) => onPatchLockScreen?.({ clock24Hour: e.currentTarget.checked })}
            />
            <span>24-hour</span>
          </label>
          <label class="sl-choice">
            <input
              type="checkbox"
              class="sl-check"
              disabled={!editable}
              checked={ls.showDate}
              onchange={(e) => onPatchLockScreen?.({ showDate: e.currentTarget.checked })}
            />
            <span>Date</span>
          </label>
        </div>
      </Row>

      <Row label="Instructions">
        <label class="sl-choice">
          <input
            type="checkbox"
            class="sl-check"
            disabled={!editable}
            checked={ls.showHint}
            onchange={(e) => onPatchLockScreen?.({ showHint: e.currentTarget.checked })}
          />
          <span>Optional hint</span>
        </label>
      </Row>

      <Row label="Public message" description="Shown on the lock screen to anyone at the desk.">
        <Field
          label="Public message"
          disabled={!editable}
          value={ls.publicMessage}
          placeholder="Optional note"
        />
      </Row>
    </Section>
  {:else if route === "Unlock methods"}
    <Section title="Return verification" description={model.unlockMethods.enrollmentSummary}>
      <Row label="Preferred method">
        <select
          class="sl-select"
          aria-label="Preferred method"
          disabled={!editable}
          value={model.unlockMethods.preferredMethod}
          onchange={(e) => onSelectUnlockMethod?.(e.currentTarget.value)}
        >
          {#each model.unlockMethods.availableMethods as method}
            <option value={method}>{method}</option>
          {/each}
        </select>
      </Row>
      <Row label="PIN status">
        <span>
          {model.unlockMethods.pinConfigured === null
            ? "Unavailable"
            : model.unlockMethods.pinConfigured
              ? "Configured"
              : "Not set"}
        </span>
      </Row>
    </Section>

    <div class="sl-actions-row">
      <Button disabled={!editable} onclick={() => onViewPin?.()}>View PIN</Button>
      <Button disabled={!editable} onclick={() => onSetPin?.()}>Set PIN</Button>
    </div>
  {:else if route === "Session"}
    <Section title="Power and network">
      <Row label="Keep awake" description="Prevent automatic sleep while protected.">
        <label class="sl-choice">
          <input
            type="checkbox"
            class="sl-check"
            disabled={!editable}
            checked={model.session.keepAwake}
            onchange={(e) => onPatchSession?.({ keepAwake: e.currentTarget.checked })}
          />
          <span>Enabled</span>
        </label>
      </Row>
      <Row label="Display power">
        <select
          class="sl-select"
          aria-label="Display power"
          disabled={!editable}
          value={model.session.displayPower}
          onchange={(e) => onPatchSession?.({ displayPower: e.currentTarget.value })}
        >
          {#each model.session.displayPowerOptions as opt}
            <option value={opt}>{opt}</option>
          {/each}
        </select>
      </Row>
      <Row label="Notify on network drop">
        <label class="sl-choice">
          <input
            type="checkbox"
            class="sl-check"
            disabled={!editable}
            checked={model.session.notifyOnNetworkDrop}
            onchange={(e) => onPatchSession?.({ notifyOnNetworkDrop: e.currentTarget.checked })}
          />
          <span>Enabled</span>
        </label>
      </Row>
      <Row label="Battery floor, heat and network">
        <span>{model.session.telemetrySummary}</span>
      </Row>
    </Section>

    <Section title="Background apps">
      <Row label="Pause background apps" description="Gentle or Strong mode">
        <span>{model.session.pausedAppsSummary}</span>
      </Row>
    </Section>

    <details class="sl-details">
      <summary>Windows protections</summary>
      <p>{model.session.hardeningSummary}</p>
    </details>
  {:else if route === "Shortcuts"}
    <Section title="Activation and startup">
      <Row label="Lock shortcut">
        <select
          class="sl-select sl-kbd"
          aria-label="Lock shortcut"
          disabled={!editable}
          value={model.shortcuts.lockChord}
          onchange={(e) => onSelectLockChord?.(e.currentTarget.value)}
        >
          {#each model.shortcuts.availableChords as chord}
            <option value={chord}>{chord}</option>
          {/each}
        </select>
      </Row>
      <Row label="Start in tray">
        <span>{model.shortcuts.startInTraySummary}</span>
      </Row>
      <Row label="Windows + L, inactivity and lid close">
        <span>{model.shortcuts.takeoverSummary}</span>
      </Row>
    </Section>
  {:else if route === "Recovery"}
    <Section title="Recovery guidance" description={model.recovery.guidance}>
      <Row label="Last service response">
        <span>{model.recovery.lastServiceResponse}</span>
      </Row>
    </Section>

    <div class="sl-actions-row">
      <Button disabled={!model.recovery.canRetry} onclick={() => onRetry?.()}>
        Check again
      </Button>
      <Button
        disabled={!model.recovery.canExportDiagnostics}
        onclick={() => onExportDiagnostics?.()}
      >
        Export diagnostics
      </Button>
    </div>
  {:else if route === "Updates"}
    <Section title="Release channel" description={model.updates.updateStatusSummary}>
      <Row label="Installed version">
        <span class="sl-tabular">{model.updates.installedVersion}</span>
      </Row>
      <Row label="Last checked">
        <span class="sl-tabular">{model.updates.lastChecked}</span>
      </Row>
      <Row label="Channel">
        <select
          class="sl-select"
          aria-label="Channel"
          disabled={!editable}
          value={model.updates.channel}
          onchange={(e) => onPatchUpdates?.({ channel: e.currentTarget.value })}
        >
          {#each model.updates.availableChannels as ch}
            <option value={ch}>{ch}</option>
          {/each}
        </select>
      </Row>
      <Row label="Check automatically">
        <label class="sl-choice">
          <input
            type="checkbox"
            class="sl-check"
            disabled={!editable}
            checked={model.updates.autoCheck}
            onchange={(e) => onPatchUpdates?.({ autoCheck: e.currentTarget.checked })}
          />
          <span>Enabled</span>
        </label>
      </Row>
    </Section>

    <div class="sl-actions-row">
      <Button disabled={!model.updates.canCheck} onclick={() => onCheckUpdates?.()}>
        Check for updates
      </Button>
    </div>
  {/if}

  {#if model.notice}
    <p class="sl-notice" role="status" style:color={model.noticeTone ? "var(--" + model.noticeTone + ")" : undefined}>
      {model.notice}
    </p>
  {/if}

  {#if model.dirty && onApply && onDiscard}
    <DraftBar
      apply={onApply}
      discard={onDiscard}
      blocked={model.saveBlockedReason ?? (editable ? "" : "Wait for verified idle state.")}
    />
  {/if}
</div>

<style>
  .sl-settings {
    display: grid;
    gap: 8px;
  }

  .sl-actions-row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 16px;
  }

  .sl-select {
    max-width: 100%;
    color: var(--label);
    background: var(--bg-cell);
    padding: 6px 12px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    min-height: 36px;
    font: inherit;
    cursor: pointer;
  }

  .sl-select:disabled {
    cursor: default;
    background: var(--bg-grouped);
    color: var(--label-2);
    border-color: var(--line);
  }

  .sl-choice-group {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 4px 16px;
  }

  .sl-choice {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    color: var(--label);
  }

  .sl-check {
    accent-color: var(--accent);
    width: 22px;
    height: 22px;
    margin: 0;
  }

  .sl-color {
    width: 44px;
    min-height: 36px;
    padding: 2px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    background: var(--bg-cell);
    cursor: pointer;
  }

  .sl-range {
    accent-color: var(--accent);
    min-height: 36px;
    max-width: 100%;
  }

  .sl-preview-box {
    min-height: 148px;
    display: grid;
    place-items: center;
    gap: 10px;
    border-radius: var(--radius-display, 6px);
    padding: 16px;
    border: 1px solid var(--line);
    text-align: center;
  }

  .sl-preview-copy {
    font-weight: 600;
  }

  .sl-preview-msg {
    margin-top: 4px;
    font-weight: 400;
  }

  .sl-preview-plate {
    background: #101d31;
    color: #ffffff;
    padding: 8px 12px;
    border-radius: var(--radius-control, 5px);
  }

  .sl-preview-tag {
    background: #101d31;
    color: #ffffff;
    font-size: var(--text-meta, 0.84375rem);
    font-weight: 600;
    padding: 2px 8px;
    border-radius: var(--radius-control, 5px);
  }

  .sl-note,
  .sl-empty,
  .sl-notice {
    margin: 8px 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-details {
    margin-top: 16px;
    padding: 12px 14px;
    background: var(--bg-grouped);
    border: 1px solid var(--line);
    border-radius: var(--radius-control, 5px);
  }

  .sl-details summary {
    cursor: pointer;
    font-weight: 600;
    color: var(--label);
  }

  .sl-details p {
    margin: 8px 0 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  @media (max-width: 719px) {
    .sl-choice-group {
      justify-content: flex-start;
    }
    .sl-select,
    .sl-choice {
      min-height: 44px;
    }
  }
</style>
