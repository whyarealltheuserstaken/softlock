<script lang="ts">
  import ui from "../../strings/ui.json";
  import type { HeatCheckMode, TriStateValue, UserSettings } from "../../ipc/bridge";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";

  let {
    draft,
    thermalSources,
    controlsDisabled,
    onUpdateDraft,
  }: {
    draft: UserSettings;
    thermalSources: string[];
    controlsDisabled: boolean;
    onUpdateDraft: (mutator: (next: UserSettings) => void) => void;
  } = $props();
</script>

<div class="sl-view-stack">
  <Section
    title="Power management"
    description="Keep background work running while protected without overriding battery or thermal safety."
  >
    <Row label={ui.keepAwakeEnabled} description="Prevent automatic system sleep while protected.">
      <input
        type="checkbox"
        class="sl-check"
        aria-label={ui.keepAwakeEnabled}
        data-testid="keep-awake-enabled"
        checked={draft.keep_awake.enabled}
        disabled={controlsDisabled}
        onchange={(event) => {
          const checked = (event.currentTarget as HTMLInputElement).checked;
          onUpdateDraft((s) => {
            s.keep_awake.enabled = checked;
          });
        }}
      />
    </Row>

    <Row label={ui.keepDisplayOnLabel}>
      <select
        id="keep-display-select"
        class="sl-select"
        aria-label={ui.keepDisplayOnLabel}
        data-testid="keep-display-on"
        value={draft.keep_awake.keep_display_on}
        disabled={controlsDisabled}
        onchange={(event) => {
          const value = (event.currentTarget as HTMLSelectElement).value as TriStateValue;
          onUpdateDraft((s) => {
            s.keep_awake.keep_display_on = value;
          });
        }}
      >
        <option value="auto">{ui.triAuto}</option>
        <option value="always">{ui.triAlways}</option>
        <option value="never">{ui.triNever}</option>
      </select>
    </Row>

    <Row
      label={ui.batteryFloorLabel}
      description="Allow normal sleep if battery drops below this threshold."
    >
      <div class="sl-range-wrap">
        <input
          id="battery-floor-input"
          type="range"
          class="sl-range"
          min="5"
          max="50"
          step="1"
          aria-label={ui.batteryFloorLabel}
          data-testid="battery-floor"
          value={draft.keep_awake.battery_floor_percent}
          disabled={controlsDisabled}
          oninput={(event) => {
            const val = Number((event.currentTarget as HTMLInputElement).value);
            onUpdateDraft((s) => {
              s.keep_awake.battery_floor_percent = val;
            });
          }}
        />
        <span class="sl-tabular sl-range-readout" data-testid="battery-floor-value">
          {draft.keep_awake.battery_floor_percent}%
        </span>
      </div>
    </Row>

    <Row label={ui.heatCheckLabel}>
      <select
        id="heat-check-select"
        class="sl-select"
        aria-label={ui.heatCheckLabel}
        data-testid="heat-check"
        value={draft.keep_awake.heat_check}
        disabled={controlsDisabled}
        onchange={(event) => {
          const value = (event.currentTarget as HTMLSelectElement).value as HeatCheckMode;
          onUpdateDraft((s) => {
            s.keep_awake.heat_check = value;
          });
        }}
      >
        <option value="auto">{ui.heatCheckAuto}</option>
        <option value="off">{ui.heatCheckOff}</option>
      </select>
    </Row>
  </Section>

  <details class="sl-disclosure" data-testid="heat-sources">
    <summary>{ui.heatSourcesHeading}</summary>
    <div class="sl-disclosure-body">
      {#if thermalSources.length > 0}
        <ul class="sl-plain-list">
          {#each thermalSources as source}
            <li>{source}</li>
          {/each}
        </ul>
      {:else}
        <p class="sl-muted">{ui.heatNoSensors}</p>
      {/if}
    </div>
  </details>

  <Section title="Network continuity">
    <Row label={ui.keepOnlineLabel}>
      <input
        type="checkbox"
        class="sl-check"
        aria-label={ui.keepOnlineLabel}
        data-testid="keep-online"
        checked={draft.network.keep_online}
        disabled={controlsDisabled}
        onchange={(event) => {
          const checked = (event.currentTarget as HTMLInputElement).checked;
          onUpdateDraft((s) => {
            s.network.keep_online = checked;
          });
        }}
      />
    </Row>

    <Row label={ui.notifyOnDropLabel}>
      <input
        type="checkbox"
        class="sl-check"
        aria-label={ui.notifyOnDropLabel}
        data-testid="notify-on-drop"
        checked={draft.network.notify_on_drop}
        disabled={controlsDisabled}
        onchange={(event) => {
          const checked = (event.currentTarget as HTMLInputElement).checked;
          onUpdateDraft((s) => {
            s.network.notify_on_drop = checked;
          });
        }}
      />
    </Row>
  </Section>
</div>

<style>
  .sl-view-stack {
    display: grid;
    gap: 8px;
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
    max-width: 100%;
  }

  .sl-select:disabled {
    background: var(--bg-grouped);
    color: var(--label-2);
    border-color: var(--line);
  }

  .sl-range-wrap {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .sl-range {
    accent-color: var(--accent);
    min-height: 36px;
    width: 160px;
    max-width: 100%;
  }

  .sl-range-readout {
    min-width: 40px;
    text-align: right;
    font-weight: 600;
    color: var(--label);
  }

  .sl-disclosure {
    margin-top: 8px;
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-control, 5px);
    background: var(--bg-grouped);
  }

  .sl-disclosure summary {
    cursor: pointer;
    font-weight: 600;
    color: var(--label);
  }

  .sl-disclosure-body {
    margin-top: 10px;
  }

  .sl-plain-list {
    margin: 0;
    padding-inline-start: 20px;
    color: var(--label-2);
    display: grid;
    gap: 4px;
  }

  .sl-muted {
    margin: 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }
</style>
