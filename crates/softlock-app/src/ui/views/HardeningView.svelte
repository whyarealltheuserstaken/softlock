<script lang="ts">
  import ui from "../../strings/ui.json";
  import type { PowerButtonMode, UserSettings } from "../../ipc/bridge";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";

  let {
    draft,
    controlsDisabled,
    onUpdateDraft,
  }: {
    draft: UserSettings;
    controlsDisabled: boolean;
    onUpdateDraft: (mutator: (next: UserSettings) => void) => void;
  } = $props();
</script>

<div class="sl-view-stack">
  <Section title={ui.hardeningHeading} description={ui.hardeningIntro}>
    <details class="sl-disclosure" data-testid="hardening-disclosure">
      <summary data-testid="hardening-summary">{ui.hardeningDisclosure}</summary>
      <div class="sl-disclosure-body">
        <Row label={ui.hardenTouchPen}>
          <input
            type="checkbox"
            class="sl-check"
            aria-label={ui.hardenTouchPen}
            data-testid="harden-touch-pen"
            checked={draft.hardening.disable_touch_pen}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              onUpdateDraft((s) => {
                s.hardening.disable_touch_pen = checked;
              });
            }}
          />
        </Row>

        <Row label={ui.hardenGamepads}>
          <input
            type="checkbox"
            class="sl-check"
            aria-label={ui.hardenGamepads}
            data-testid="harden-gamepads"
            checked={draft.hardening.disable_game_controllers}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              onUpdateDraft((s) => {
                s.hardening.disable_game_controllers = checked;
              });
            }}
          />
        </Row>

        <Row label={ui.hardenUac}>
          <input
            type="checkbox"
            class="sl-check"
            aria-label={ui.hardenUac}
            data-testid="harden-uac"
            checked={draft.hardening.uac_require_credentials}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              onUpdateDraft((s) => {
                s.hardening.uac_require_credentials = checked;
              });
            }}
          />
        </Row>

        <Row label={ui.hardenNotifications}>
          <input
            type="checkbox"
            class="sl-check"
            aria-label={ui.hardenNotifications}
            data-testid="harden-notifications"
            checked={draft.hardening.suppress_notifications}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              onUpdateDraft((s) => {
                s.hardening.suppress_notifications = checked;
              });
            }}
          />
        </Row>

        <Row label={ui.hardenAccessibility}>
          <input
            type="checkbox"
            class="sl-check"
            aria-label={ui.hardenAccessibility}
            data-testid="harden-accessibility"
            checked={draft.hardening.stop_accessibility_input}
            disabled={controlsDisabled}
            onchange={(event) => {
              const checked = (event.currentTarget as HTMLInputElement).checked;
              onUpdateDraft((s) => {
                s.hardening.stop_accessibility_input = checked;
              });
            }}
          />
        </Row>

        <Row label={ui.hardenPowerButton}>
          <select
            id="power-button-select"
            class="sl-select"
            aria-label={ui.hardenPowerButton}
            data-testid="harden-power-button"
            value={draft.hardening.power_button}
            disabled={controlsDisabled}
            onchange={(event) => {
              const value = (event.currentTarget as HTMLSelectElement).value as PowerButtonMode;
              onUpdateDraft((s) => {
                s.hardening.power_button = value;
              });
            }}
          >
            <option value="do_nothing">{ui.powerButtonDoNothing}</option>
            <option value="default">{ui.powerButtonDefault}</option>
          </select>
        </Row>
      </div>
    </details>
  </Section>
</div>

<style>
  .sl-view-stack {
    display: grid;
    gap: 8px;
  }

  .sl-disclosure {
    margin-top: 12px;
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
    margin-top: 8px;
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
</style>
