<script lang="ts">
  import product from "../../strings/product-name.json";
  import ui from "../../strings/ui.json";
  import type { ScreenDisplayMode, UserSettings } from "../../ipc/bridge";
  import Banner from "../Banner.svelte";
  import Button from "../Button.svelte";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";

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

  let {
    draft,
    controlsDisabled,
    previewError,
    onUpdateDraft,
    onOpenPreview,
  }: {
    draft: UserSettings;
    controlsDisabled: boolean;
    previewError: string | null;
    onUpdateDraft: (mutator: (next: UserSettings) => void) => void;
    onOpenPreview: () => void;
  } = $props();

  let now = $state(new Date());

  $effect(() => {
    const id = setInterval(() => {
      now = new Date();
    }, 30000);
    return () => clearInterval(id);
  });

  function hexToRgb(hex: string): [number, number, number] {
    const clean = /^#[0-9a-fA-F]{6}$/.test(hex) ? hex : "#0F1726";
    return [
      parseInt(clean.slice(1, 3), 16),
      parseInt(clean.slice(3, 5), 16),
      parseInt(clean.slice(5, 7), 16),
    ];
  }

  function hexToRgba(hex: string, alpha: number): string {
    const [r, g, b] = hexToRgb(hex);
    return `rgba(${r}, ${g}, ${b}, ${alpha})`;
  }

  function relativeLuminance(r: number, g: number, b: number): number {
    const toLinear = (c: number) => {
      const s = c / 255;
      return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
    };
    return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
  }

  let previewOpacity = $derived(
    draft.lock.display === "opaque"
      ? 1
      : draft.lock.display === "dimmed"
        ? draft.lock.dim_percent / 100
        : 0.08,
  );

  let contrastRatio = $derived.by(() => {
    const [br, bg, bb] = hexToRgb(draft.lock.background_color);
    const [tr, tg, tb] = hexToRgb(draft.lock.text_color);
    const alpha = Math.max(0.3, Math.min(1, draft.lock.text_opacity / 100));
    // Blend text over background at current text opacity for an honest opaque-surface estimate.
    const er = tr * alpha + br * (1 - alpha);
    const eg = tg * alpha + bg * (1 - alpha);
    const eb = tb * alpha + bb * (1 - alpha);
    const l1 = relativeLuminance(er, eg, eb);
    const l2 = relativeLuminance(br, bg, bb);
    const bright = Math.max(l1, l2);
    const dark = Math.min(l1, l2);
    return (bright + 0.05) / (dark + 0.05);
  });

  let formattedClock = $derived(
    new Intl.DateTimeFormat(undefined, {
      hour: "2-digit",
      minute: "2-digit",
      hour12: !draft.lock.clock_24h,
    }).format(now),
  );

  let formattedDate = $derived(
    new Intl.DateTimeFormat(undefined, {
      weekday: "long",
      month: "long",
      day: "numeric",
    }).format(now),
  );

  let messageLength = $derived([...draft.lock.message].length);

  function setMode(mode: ScreenDisplayMode) {
    onUpdateDraft((s) => {
      s.lock.display = mode;
    });
  }
</script>

<div class="sl-look-layout">
  <div class="sl-look-controls">
    <Section
      title="Desktop visibility"
      description="Choose how much of your signed-in desktop remains visible at the desk while input is blocked."
    >
      <div class="sl-mode-list" role="radiogroup" aria-label={ui.displayModeLegend}>
        <label class="sl-mode-option" data-selected={draft.lock.display === "opaque"}>
          <input
            type="radio"
            name="display-mode"
            value="opaque"
            data-testid="display-opaque"
            checked={draft.lock.display === "opaque"}
            disabled={controlsDisabled}
            onchange={() => setMode("opaque")}
          />
          <span class="sl-mode-copy">
            <strong>{ui.displayOpaque}</strong>
            <small>{ui.displayOpaqueDesc}</small>
          </span>
        </label>

        <label class="sl-mode-option" data-selected={draft.lock.display === "dimmed"}>
          <input
            type="radio"
            name="display-mode"
            value="dimmed"
            data-testid="display-dimmed"
            checked={draft.lock.display === "dimmed"}
            disabled={controlsDisabled}
            onchange={() => setMode("dimmed")}
          />
          <span class="sl-mode-copy">
            <strong>{ui.displayDimmed}</strong>
            <small>{ui.displayDimmedDesc}</small>
          </span>
        </label>

        <label class="sl-mode-option" data-selected={draft.lock.display === "transparent"}>
          <input
            type="radio"
            name="display-mode"
            value="transparent"
            data-testid="display-transparent"
            checked={draft.lock.display === "transparent"}
            disabled={controlsDisabled}
            onchange={() => setMode("transparent")}
          />
          <span class="sl-mode-copy">
            <strong>{ui.displayTransparent}</strong>
            <small>{ui.displayTransparentDesc}</small>
          </span>
        </label>
      </div>

      {#if draft.lock.display !== "opaque"}
        <div class="sl-inline-banner">
          <Banner
            tone="warn"
            title="Desktop visible at the desk"
            message="People nearby may see open windows while physical input is blocked."
          />
        </div>
      {/if}

      {#if draft.lock.display === "dimmed"}
        <Row
          label={ui.dimPercentLabel}
          description="Controls how strongly the overlay darkens the desktop behind it."
        >
          <div class="sl-range-wrap">
            <input
              id="dim-percent-input"
              type="range"
              class="sl-range"
              min="10"
              max="90"
              step="5"
              aria-label={ui.dimPercentLabel}
              data-testid="dim-percent"
              value={draft.lock.dim_percent}
              disabled={controlsDisabled}
              oninput={(event) => {
                const val = Number((event.currentTarget as HTMLInputElement).value);
                onUpdateDraft((s) => {
                  s.lock.dim_percent = val;
                });
              }}
            />
            <span class="sl-tabular sl-range-readout" data-testid="dim-percent-value">
              {draft.lock.dim_percent}%
            </span>
          </div>
        </Row>
      {/if}
    </Section>

    <Section title="Clock, date and instructions">
      <Row label={ui.showClockLabel}>
        <input
          type="checkbox"
          class="sl-check"
          aria-label={ui.showClockLabel}
          data-testid="show-clock"
          checked={draft.lock.show_clock}
          disabled={controlsDisabled}
          onchange={(event) => {
            const checked = (event.currentTarget as HTMLInputElement).checked;
            onUpdateDraft((s) => {
              s.lock.show_clock = checked;
            });
          }}
        />
      </Row>

      <Row label={ui.clock24hLabel}>
        <input
          type="checkbox"
          class="sl-check"
          aria-label={ui.clock24hLabel}
          data-testid="clock-24h"
          checked={draft.lock.clock_24h}
          disabled={controlsDisabled || !draft.lock.show_clock}
          onchange={(event) => {
            const checked = (event.currentTarget as HTMLInputElement).checked;
            onUpdateDraft((s) => {
              s.lock.clock_24h = checked;
            });
          }}
        />
      </Row>

      <Row label={ui.showDateLabel}>
        <input
          type="checkbox"
          class="sl-check"
          aria-label={ui.showDateLabel}
          data-testid="show-date"
          checked={draft.lock.show_date}
          disabled={controlsDisabled}
          onchange={(event) => {
            const checked = (event.currentTarget as HTMLInputElement).checked;
            onUpdateDraft((s) => {
              s.lock.show_date = checked;
            });
          }}
        />
      </Row>

      <Row label={ui.showUnlockHintLabel}>
        <input
          type="checkbox"
          class="sl-check"
          aria-label={ui.showUnlockHintLabel}
          data-testid="show-unlock-hint"
          checked={draft.lock.show_unlock_hint}
          disabled={controlsDisabled}
          onchange={(event) => {
            const checked = (event.currentTarget as HTMLInputElement).checked;
            onUpdateDraft((s) => {
              s.lock.show_unlock_hint = checked;
            });
          }}
        />
      </Row>
    </Section>

    <Section title="Colors and readability">
      {#if draft.lock.display !== "transparent"}
        <Row label={ui.backgroundColorLabel}>
          <div class="sl-color-group">
            <input
              id="bg-color-input"
              type="color"
              class="sl-color"
              aria-label={ui.backgroundColorLabel}
              data-testid="bg-color"
              value={draft.lock.background_color}
              disabled={controlsDisabled}
              oninput={(event) => {
                const val = (event.currentTarget as HTMLInputElement).value.toUpperCase();
                onUpdateDraft((s) => {
                  s.lock.background_color = val;
                });
              }}
            />
            {#each BG_PRESETS as preset}
              <button
                type="button"
                class="sl-swatch"
                title={preset.label}
                aria-label={`${ui.backgroundColorLabel}: ${preset.label}`}
                disabled={controlsDisabled}
                data-active={draft.lock.background_color.toUpperCase() === preset.value}
                style={`background-color: ${preset.value};`}
                onclick={() => {
                  onUpdateDraft((s) => {
                    s.lock.background_color = preset.value;
                  });
                }}
              ></button>
            {/each}
          </div>
        </Row>
      {/if}

      <Row label={ui.textColorLabel}>
        <div class="sl-color-group">
          <input
            id="text-color-input"
            type="color"
            class="sl-color"
            aria-label={ui.textColorLabel}
            data-testid="text-color"
            value={draft.lock.text_color}
            disabled={controlsDisabled}
            oninput={(event) => {
              const val = (event.currentTarget as HTMLInputElement).value.toUpperCase();
              onUpdateDraft((s) => {
                s.lock.text_color = val;
              });
            }}
          />
          {#each TEXT_PRESETS as preset}
            <button
              type="button"
              class="sl-swatch"
              title={preset.label}
              aria-label={`${ui.textColorLabel}: ${preset.label}`}
              disabled={controlsDisabled}
              data-active={draft.lock.text_color.toUpperCase() === preset.value}
              style={`background-color: ${preset.value};`}
              onclick={() => {
                onUpdateDraft((s) => {
                  s.lock.text_color = preset.value;
                });
              }}
            ></button>
          {/each}
        </div>
      </Row>

      <Row label={ui.textOpacityLabel} description={ui.textOpacityHint}>
        <div class="sl-range-wrap">
          <input
            id="text-opacity-input"
            type="range"
            class="sl-range"
            min="30"
            max="100"
            step="5"
            aria-label={ui.textOpacityLabel}
            data-testid="text-opacity"
            value={draft.lock.text_opacity}
            disabled={controlsDisabled}
            oninput={(event) => {
              const val = Number((event.currentTarget as HTMLInputElement).value);
              onUpdateDraft((s) => {
                s.lock.text_opacity = val;
              });
            }}
          />
          <span class="sl-tabular sl-range-readout" data-testid="text-opacity-value">
            {draft.lock.text_opacity}%
          </span>
        </div>
      </Row>

      {#if draft.lock.display === "opaque"}
        <Row
          label="Estimated text contrast"
          description="Calculated from your selected background, text color, and opacity."
        >
          <span
            class="sl-contrast-pill sl-tabular"
            data-low={contrastRatio < 4.5}
            data-testid="preview-contrast"
          >
            {contrastRatio.toFixed(1)}:1 · {contrastRatio >= 4.5 ? "Readable" : "Low contrast"}
          </span>
        </Row>
      {/if}
    </Section>

    <Section title="Public message and shortcut">
      <Row
        label={ui.lockMessageLabel}
        description={`Visible to anyone at the desk (${messageLength} / 200 characters).`}
      >
        <input
          id="lock-message-input"
          type="text"
          class="sl-input"
          maxlength="200"
          aria-label={ui.lockMessageLabel}
          placeholder={ui.lockMessagePlaceholder}
          data-testid="lock-message"
          value={draft.lock.message}
          disabled={controlsDisabled}
          oninput={(event) => {
            const val = (event.currentTarget as HTMLInputElement).value;
            onUpdateDraft((s) => {
              s.lock.message = val;
            });
          }}
        />
      </Row>

      <Row label={ui.hotkeyLabel} description={ui.hotkeyHint}>
        <input
          id="lock-hotkey-input"
          type="text"
          class="sl-input sl-kbd"
          aria-label={ui.hotkeyLabel}
          data-testid="lock-hotkey"
          value={draft.lock.hotkey}
          disabled={controlsDisabled}
          oninput={(event) => {
            const val = (event.currentTarget as HTMLInputElement).value;
            onUpdateDraft((s) => {
              s.lock.hotkey = val;
            });
          }}
        />
      </Row>
    </Section>

    <Section
      title="Auto-lock triggers"
      description={`Automatically activate ${product.productName} after inactivity or when closing your laptop lid. Windows reserves Win+L at the system level while unlocked, so use the custom shortcut above for instant manual locking.`}
    >
      <Row label={ui.wizardTakeoverIdle} description={ui.wizardTakeoverIdleTradeoff}>
        <input
          type="checkbox"
          class="sl-check"
          aria-label={ui.wizardTakeoverIdle}
          data-testid="takeover-idle-lock"
          checked={draft.takeover.idle_lock}
          disabled={controlsDisabled}
          onchange={(event) => {
            const checked = (event.currentTarget as HTMLInputElement).checked;
            onUpdateDraft((s) => {
              s.takeover.idle_lock = checked;
            });
          }}
        />
      </Row>

      {#if draft.takeover.idle_lock}
        <Row label="Inactivity timeout (minutes)" description="Wait between 1 and 240 minutes before locking.">
          <input
            type="number"
            class="sl-input sl-tabular"
            style="width: 6rem;"
            min="1"
            max="240"
            aria-label="Inactivity timeout (minutes)"
            data-testid="takeover-idle-minutes"
            value={draft.takeover.idle_minutes}
            disabled={controlsDisabled}
            oninput={(event) => {
              const raw = Number((event.currentTarget as HTMLInputElement).value);
              const clamped = Number.isFinite(raw) ? Math.min(240, Math.max(1, Math.round(raw))) : 10;
              onUpdateDraft((s) => {
                s.takeover.idle_minutes = clamped;
              });
            }}
          />
        </Row>
      {/if}

      <Row label={ui.wizardTakeoverLid} description={ui.wizardTakeoverLidTradeoff}>
        <input
          type="checkbox"
          class="sl-check"
          aria-label={ui.wizardTakeoverLid}
          data-testid="takeover-lid-close"
          checked={draft.takeover.lid_close}
          disabled={controlsDisabled}
          onchange={(event) => {
            const checked = (event.currentTarget as HTMLInputElement).checked;
            onUpdateDraft((s) => {
              s.takeover.lid_close = checked;
            });
          }}
        />
      </Row>
    </Section>

    <div class="sl-actions-bar">
      <Button
        disabled={controlsDisabled}
        testId="preview-lock-screen"
        onclick={onOpenPreview}
      >
        {ui.previewButton}
      </Button>
      <Button
        primary
        type="submit"
        disabled={controlsDisabled}
        testId="save-settings"
      >
        {ui.saveSettings}
      </Button>
    </div>
    <p class="sl-helper-note">{ui.previewHint}</p>
    {#if previewError}
      <p class="sl-field-error" data-testid="preview-error" role="alert">{previewError}</p>
    {/if}
  </div>

  <aside class="sl-look-preview-col" aria-label="Approximate lock screen preview">
    <div class="sl-preview-sticky">
      <div class="sl-preview-frame" data-testid="live-preview-card" aria-label={ui.previewButton}>
        <div class="sl-preview-desktop" aria-hidden="true">
          <div class="sl-mock-win">
            <span class="sl-mock-bar"></span>
            <span class="sl-mock-line w70"></span>
            <span class="sl-mock-line w90"></span>
            <span class="sl-mock-line w55"></span>
          </div>
        </div>
        <div
          class="sl-preview-overlay"
          style={`background-color: ${hexToRgba(draft.lock.background_color, previewOpacity)};`}
        >
          <span class="sl-preview-badge">Approximate preview · Not a live lock</span>
          <div
            class="sl-preview-inner"
            style={`color: ${draft.lock.text_color}; opacity: ${draft.lock.text_opacity / 100};`}
          >
            <p class="sl-preview-title">{product.productName}</p>
            {#if draft.lock.show_clock}
              <p class="sl-preview-clock sl-tabular" data-testid="preview-clock">
                {formattedClock}
              </p>
            {/if}
            {#if draft.lock.show_date}
              <p class="sl-preview-date" data-testid="preview-date">{formattedDate}</p>
            {/if}
            {#if draft.lock.show_unlock_hint}
              <p class="sl-preview-caption">{ui.previewWindowCaption}</p>
            {/if}
            {#if draft.lock.message}
              <p class="sl-preview-message" data-testid="preview-message">{draft.lock.message}</p>
            {/if}
          </div>
        </div>
      </div>
      <p class="sl-preview-footnote">
        Sample surface illustrating your unsaved draft. Actual monitor rendering may vary.
      </p>
    </div>
  </aside>
</div>

<style>
  .sl-look-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(260px, 340px);
    gap: 28px;
    align-items: start;
  }

  .sl-look-controls {
    min-width: 0;
  }

  .sl-look-preview-col {
    min-width: 0;
  }

  .sl-preview-sticky {
    position: sticky;
    top: 16px;
  }

  .sl-mode-list {
    display: grid;
    gap: 8px;
    padding: 12px 0;
  }

  .sl-mode-option {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-radius: var(--radius-control, 5px);
    background: var(--bg-cell);
    cursor: pointer;
    transition: border-color 120ms ease, background-color 120ms ease;
  }

  .sl-mode-option[data-selected="true"] {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .sl-mode-option input[type="radio"] {
    margin-top: 3px;
    width: 18px;
    height: 18px;
    accent-color: var(--accent);
    flex-shrink: 0;
  }

  .sl-mode-copy {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  .sl-mode-copy strong {
    color: var(--label);
    font-weight: 600;
  }

  .sl-mode-copy small {
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
    line-height: 1.4;
  }

  .sl-inline-banner {
    margin: 4px 0 8px;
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
    min-width: 44px;
    text-align: right;
    font-weight: 600;
    color: var(--label);
  }

  .sl-check {
    accent-color: var(--accent);
    width: 22px;
    height: 22px;
    margin: 0;
    cursor: pointer;
  }

  .sl-color-group {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .sl-color {
    width: 40px;
    height: 36px;
    padding: 2px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    background: var(--bg-cell);
    cursor: pointer;
  }

  .sl-swatch {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 2px solid var(--edge);
    padding: 0;
    cursor: pointer;
  }

  .sl-swatch[data-active="true"] {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .sl-swatch:disabled,
  .sl-color:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .sl-contrast-pill {
    display: inline-block;
    padding: 3px 10px;
    border-radius: 999px;
    font-size: var(--text-meta, 0.84375rem);
    font-weight: 600;
    background: var(--bg-grouped);
    color: var(--good);
    border: 1px solid var(--line);
  }

  .sl-contrast-pill[data-low="true"] {
    color: var(--warn);
  }

  .sl-input {
    width: 260px;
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

  .sl-actions-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 20px;
  }

  .sl-helper-note {
    margin: 8px 0 0;
    font-size: var(--text-meta, 0.84375rem);
    color: var(--label-2);
  }

  .sl-field-error {
    margin: 8px 0 0;
    color: var(--bad);
    font-weight: 600;
  }

  .sl-preview-frame {
    position: relative;
    min-height: 220px;
    border-radius: var(--radius-display, 6px);
    border: 1px solid var(--line);
    overflow: hidden;
    background: var(--workspace-bg, #c5dcfa);
  }

  .sl-preview-desktop {
    position: absolute;
    inset: 0;
    padding: 18px;
    display: grid;
    place-items: center;
  }

  .sl-mock-win {
    width: 82%;
    height: 76%;
    background: #ffffff;
    border-radius: 6px;
    padding: 12px;
    display: grid;
    gap: 8px;
    align-content: start;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.08);
  }

  .sl-mock-bar {
    height: 10px;
    width: 100%;
    border-radius: 3px;
    background: #d0def0;
  }

  .sl-mock-line {
    height: 8px;
    border-radius: 3px;
    background: #b6c7df;
  }

  .sl-mock-line.w70 { width: 70%; }
  .sl-mock-line.w90 { width: 90%; }
  .sl-mock-line.w55 { width: 55%; }

  .sl-preview-overlay {
    position: relative;
    z-index: 1;
    min-height: 220px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
  }

  .sl-preview-badge {
    font-size: 0.75rem;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 4px;
    background: rgba(15, 23, 38, 0.88);
    color: #ffffff;
  }

  .sl-preview-inner {
    display: grid;
    gap: 4px;
    max-width: 100%;
    overflow-wrap: anywhere;
  }

  .sl-preview-title {
    margin: 0;
    font-size: 0.875rem;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  .sl-preview-clock {
    margin: 0;
    font-size: 2rem;
    font-weight: 600;
    line-height: 1.1;
  }

  .sl-preview-date {
    margin: 0;
    font-size: 0.9375rem;
  }

  .sl-preview-caption,
  .sl-preview-message {
    margin: 4px 0 0;
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-preview-footnote {
    margin: 8px 0 0;
    font-size: var(--text-meta, 0.84375rem);
    color: var(--label-2);
    line-height: 1.4;
  }

  @media (max-width: 899px) {
    .sl-look-layout {
      grid-template-columns: 1fr;
    }

    .sl-look-preview-col {
      order: -1;
    }

    .sl-preview-sticky {
      position: static;
    }
  }
</style>
