<script lang="ts">
  import ui from "../../strings/ui.json";
  import type { OwnerView, UserSettings } from "../../ipc/bridge";
  import Banner from "../Banner.svelte";
  import Button from "../Button.svelte";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";

  let {
    draft,
    runningApps,
    controlsDisabled,
    onUpdateDraft,
    onTogglePauseApp,
    onSetPauseAppMode,
  }: {
    draft: UserSettings;
    runningApps: OwnerView["runningApps"];
    controlsDisabled: boolean;
    onUpdateDraft: (mutator: (next: UserSettings) => void) => void;
    onTogglePauseApp: (path: string, checked: boolean) => void;
    onSetPauseAppMode: (path: string, mode: "efficiency" | "suspend") => void;
  } = $props();

  let hasSuspend = $derived(draft.pause.apps.some((app) => app.mode === "suspend"));
</script>

<div class="sl-view-stack">
  <Section title={ui.pauseHeading} description={ui.pauseIntro}>
    <Row label={ui.pauseEnabledLabel}>
      <input
        type="checkbox"
        class="sl-check"
        aria-label={ui.pauseEnabledLabel}
        data-testid="pause-enabled"
        checked={draft.pause.enabled}
        disabled={controlsDisabled}
        onchange={(event) => {
          const checked = (event.currentTarget as HTMLInputElement).checked;
          onUpdateDraft((s) => {
            s.pause.enabled = checked;
          });
        }}
      />
    </Row>
  </Section>

  <Section title="Detected applications">
    <ul class="sl-app-list" data-testid="pause-picker-list">
      {#each runningApps as app (app.path)}
        {@const slug = app.name.toLowerCase().replace(/\s+/g, "-")}
        {@const selected = draft.pause.apps.some((entry) => entry.path === app.path)}
        {@const mode = draft.pause.apps.find((entry) => entry.path === app.path)?.mode ?? "efficiency"}
        <li class="sl-app-row" data-testid={`pause-app-${slug}`}>
          {#if app.suggested}
            <label class="sl-app-check">
              <input
                type="checkbox"
                class="sl-check"
                data-testid={`pause-toggle-${slug}`}
                checked={selected}
                disabled={controlsDisabled}
                onchange={(event) => {
                  onTogglePauseApp(app.path, (event.currentTarget as HTMLInputElement).checked);
                }}
              />
              <span class="sl-app-name">{app.name}</span>
            </label>
            {#if selected}
              <select
                class="sl-select"
                aria-label={`Pause mode for ${app.name}`}
                data-testid={`pause-mode-${slug}`}
                value={mode}
                disabled={controlsDisabled}
                onchange={(event) => {
                  const val = (event.currentTarget as HTMLSelectElement).value as
                    | "efficiency"
                    | "suspend";
                  onSetPauseAppMode(app.path, val);
                }}
              >
                <option value="efficiency">{ui.pauseModeEfficiency}</option>
                <option value="suspend">{ui.pauseModeSuspend}</option>
              </select>
            {/if}
          {:else}
            <span class="sl-unpausable" data-testid={`pause-unpausable-${slug}`}>
              <strong>{app.name}</strong> — {ui.pauseUnpausableLabel}: {app.skipReason}
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  </Section>

  {#if hasSuspend}
    <div data-testid="pause-suspend-warning" role="note">
      <Banner tone="warn" title="Suspend mode selected" message={ui.pauseSuspendWarning} />
    </div>
  {/if}

  <div class="sl-actions-bar">
    <Button primary type="submit" disabled={controlsDisabled} testId="save-pause-settings">
      {ui.saveSettings}
    </Button>
  </div>
</div>

<style>
  .sl-view-stack {
    display: grid;
    gap: 8px;
  }

  .sl-app-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .sl-app-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
    min-height: 50px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }

  .sl-app-check {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    cursor: pointer;
    color: var(--label);
  }

  .sl-app-name {
    font-weight: 500;
  }

  .sl-unpausable {
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-check {
    accent-color: var(--accent);
    width: 22px;
    height: 22px;
    margin: 0;
    cursor: pointer;
  }

  .sl-select {
    color: var(--label);
    background: var(--bg-cell);
    padding: 6px 12px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    min-height: 36px;
    font: inherit;
  }

  .sl-select:disabled {
    background: var(--bg-grouped);
    color: var(--label-2);
    border-color: var(--line);
  }

  .sl-actions-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 16px;
  }
</style>
