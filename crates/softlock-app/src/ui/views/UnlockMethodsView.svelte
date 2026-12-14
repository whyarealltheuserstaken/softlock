<script lang="ts">
  import product from "../../strings/product-name.json";
  import ui from "../../strings/ui.json";
  import type { UserSettings } from "../../ipc/bridge";
  import Button from "../Button.svelte";
  import Section from "../Section.svelte";

  const ALL_UNLOCK_METHODS = ["windows_hello", "os_password", "softlock_pin"] as const;
  type UnlockMethodKey = (typeof ALL_UNLOCK_METHODS)[number];

  let {
    draft,
    controlsDisabled,
    unlockFieldError,
    onToggleUnlockMethod,
    onMoveUnlockMethod,
  }: {
    draft: UserSettings;
    controlsDisabled: boolean;
    unlockFieldError: string | null;
    onToggleUnlockMethod: (id: UnlockMethodKey, checked: boolean) => void;
    onMoveUnlockMethod: (id: UnlockMethodKey, delta: -1 | 1) => void;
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
