<script lang="ts">
  import product from "../../strings/product-name.json";
  import ui from "../../strings/ui.json";
  import { pinErrorText, type OwnerView, type UserSettings } from "../../ipc/bridge";
  import Button from "../Button.svelte";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";

  const ALL_UNLOCK_METHODS = ["windows_hello", "os_password", "softlock_pin"] as const;
  type UnlockMethodKey = (typeof ALL_UNLOCK_METHODS)[number];

  let {
    view,
    draft,
    controlsDisabled,
    unlockFieldError,
    pin = $bindable(""),
    pinSavedMessage,
    revealedPin,
    revealingPin,
    revealPinError,
    onToggleUnlockMethod,
    onMoveUnlockMethod,
    onPinEdit,
    onSavePin,
    onViewPin,
  }: {
    view: OwnerView;
    draft: UserSettings;
    controlsDisabled: boolean;
    unlockFieldError: string | null;
    pin: string;
    pinSavedMessage: boolean;
    revealedPin: string | null;
    revealingPin: boolean;
    revealPinError: string | null;
    onToggleUnlockMethod: (id: UnlockMethodKey, checked: boolean) => void;
    onMoveUnlockMethod: (id: UnlockMethodKey, delta: -1 | 1) => void;
    onPinEdit: () => void;
    onSavePin: () => void;
    onViewPin: () => void;
  } = $props();

  function unlockMethodLabel(id: UnlockMethodKey): string {
    if (id === "windows_hello") return ui.unlockMethodHello;
    if (id === "os_password") return ui.unlockMethodPassword;
    return `${product.productName} ${ui.unlockMethodPin}`;
  }

  let orderedMethods = $derived.by((): UnlockMethodKey[] => {
    const present = draft.unlock.methods.filter((m): m is UnlockMethodKey =>
      (ALL_UNLOCK_METHODS as readonly string[]).includes(m),
    );
    const rest = ALL_UNLOCK_METHODS.filter((m) => !present.includes(m));
    return [...present, ...rest];
  });
</script>

<div class="sl-view-stack">
  <Section title={ui.unlockHeading} description={ui.unlockIntro}>
    <ul class="sl-method-list" data-testid="unlock-methods-list">
      {#each orderedMethods as methodId (methodId)}
        {@const enabledIndex = draft.unlock.methods.indexOf(methodId)}
        {@const isEnabled = enabledIndex >= 0}
        <li class="sl-method-row" data-testid={`unlock-row-${methodId}`}>
          <label class="sl-method-check">
            <input
              type="checkbox"
              class="sl-check"
              data-testid={`unlock-toggle-${methodId}`}
              checked={isEnabled}
              disabled={controlsDisabled}
              onchange={(event) => {
                const input = event.currentTarget as HTMLInputElement;
                onToggleUnlockMethod(methodId, input.checked);
                input.checked = draft.unlock.methods.includes(methodId);
              }}
            />
            <span class="sl-method-label">
              <span>{unlockMethodLabel(methodId)}</span>
              {#if isEnabled}
                <small class="sl-priority-tag">Priority {enabledIndex + 1}</small>
              {/if}
            </span>
          </label>
          <div class="sl-method-actions">
            <Button
              testId={`unlock-up-${methodId}`}
              ariaLabel={`${ui.moveUp}: ${unlockMethodLabel(methodId)}`}
              disabled={controlsDisabled || !isEnabled || enabledIndex <= 0}
              onclick={() => onMoveUnlockMethod(methodId, -1)}
            >
              {ui.moveUp}
            </Button>
            <Button
              testId={`unlock-down-${methodId}`}
              ariaLabel={`${ui.moveDown}: ${unlockMethodLabel(methodId)}`}
              disabled={controlsDisabled ||
                !isEnabled ||
                enabledIndex >= draft.unlock.methods.length - 1}
              onclick={() => onMoveUnlockMethod(methodId, 1)}
            >
              {ui.moveDown}
            </Button>
          </div>
        </li>
      {/each}
    </ul>
  </Section>

  {#if unlockFieldError}
    <p class="sl-field-error" data-testid="unlock-field-error" role="alert">
      {unlockFieldError}
    </p>
  {/if}

  <div class="sl-actions-bar">
    <Button primary type="submit" disabled={controlsDisabled} testId="save-unlock-methods">
      {ui.saveSettings}
    </Button>
  </div>

  <Section
    title={ui.pinLabel}
    description="Used to unlock when Windows Hello is unavailable or skipped."
  >
    <div class="sl-pin-form">
      <Row label={ui.pinLabel} description="Enter at least 6 characters to set or update your PIN.">
        <input
          id="pin-input"
          class="sl-input"
          aria-label={ui.pinLabel}
          data-testid="pin"
          type="password"
          bind:value={pin}
          oninput={onPinEdit}
          onkeydown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              onSavePin();
            }
          }}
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
        <Button type="button" disabled={controlsDisabled} testId="set-pin" onclick={onSavePin}>
          {ui.setPin}
        </Button>
        <Button
          type="button"
          disabled={controlsDisabled || revealingPin}
          testId="view-pin"
          onclick={onViewPin}
        >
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
    </div>
  </Section>
</div>

<style>
  .sl-view-stack {
    display: grid;
    gap: 8px;
  }

  .sl-method-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .sl-method-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
    min-height: 54px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }

  .sl-method-check {
    display: inline-flex;
    align-items: center;
    gap: 12px;
    cursor: pointer;
    color: var(--label);
  }

  .sl-method-label {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 500;
  }

  .sl-priority-tag {
    font-size: var(--text-meta, 0.84375rem);
    font-weight: 400;
    color: var(--label-2);
  }

  .sl-method-actions {
    display: flex;
    gap: 8px;
  }

  .sl-check {
    accent-color: var(--accent);
    width: 22px;
    height: 22px;
    margin: 0;
    cursor: pointer;
  }

  .sl-pin-form {
    display: grid;
    gap: 10px;
  }

  .sl-input {
    font: inherit;
    padding: 8px 12px;
    border-radius: var(--radius-control, 6px);
    border: 1px solid var(--edge);
    background: var(--bg-cell);
    color: var(--label);
    min-width: 200px;
  }

  .sl-pin-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding-top: 4px;
  }

  .sl-save-confirm {
    margin: 0;
    color: var(--good);
    font-weight: 500;
  }

  .sl-muted {
    margin: 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-revealed-pin {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-radius: var(--radius-control, 6px);
    border: 1px solid var(--edge);
    background: var(--bg-grouped);
  }

  .sl-revealed-pin-value {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 1.05rem;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--label);
  }

  .sl-field-error {
    margin: 8px 0 0;
    color: var(--bad);
    font-weight: 600;
  }

  .sl-actions-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 16px;
  }
</style>
