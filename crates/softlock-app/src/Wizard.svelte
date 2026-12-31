<script lang="ts">
  import { onDestroy } from "svelte";
  import product from "./strings/product-name.json";
  import ui from "./strings/ui.json";
  import { serviceTransparency } from "./strings/transparency";
  import {
    cloneSettings,
    type IpcBridge,
    type OwnerView,
    type UserSettings,
  } from "./ipc/bridge";

  interface Props {
    bridge: IpcBridge;
    view: OwnerView;
    onFinish: () => void;
    onCancel?: () => void;
  }

  let { bridge, view, onFinish, onCancel }: Props = $props();

  const TOTAL_STEPS = 10;
  let step = $state(1);
  let draft = $state<UserSettings>(cloneSettings(view.settings));
  let failClosedChecked = $state(view.failClosedAcknowledged);
  let pinInput = $state("");
  let pinSaved = $state(false);
  let pinPending = $state(false);
  let pinError = $state<string | null>(null);
  let pinAttemptSeq = 0;
  let pinInputGen = 0;
  let savePending = $state(false);
  let saveError = $state<string | null>(null);
  let saveAttemptSeq = 0;
  let testLockStarted = $state(false);
  let testLockCompleted = $state(false);
  let observedLock = $state(false);

  onDestroy(() => {
    pinAttemptSeq++;
    saveAttemptSeq++;
  });

  function goStep(next: number) {
    pinAttemptSeq++;
    saveAttemptSeq++;
    pinPending = false;
    savePending = false;
    pinError = null;
    saveError = null;
    step = Math.max(1, Math.min(TOTAL_STEPS, next));
  }

  $effect(() => {
    if (!view.editing) {
      pinInput = "";
      pinSaved = false;
    }
    if (view.state === "Unknown") {
      testLockStarted = false;
      testLockCompleted = false;
      observedLock = false;
    }
    if (testLockStarted && view.state === "Locked") observedLock = true;
    if (testLockStarted && observedLock && bridge.kind === "fake" && !view.locked && view.state === "Unlocked") {
      testLockCompleted = true;
    }
  });

  function stepLabel(): string {
    return ui.wizardStepOf
      .replace("{step}", String(step))
      .replace("{total}", String(TOTAL_STEPS));
  }

  function slug(text: string): string {
    return text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
  }

  function togglePauseApp(path: string, checked: boolean) {
    if (checked) {
      if (!draft.pause.apps.some((a) => a.path === path)) {
        draft.pause.apps = [...draft.pause.apps, { path, mode: "efficiency" }];
      }
      draft.pause.enabled = true;
    } else {
      draft.pause.apps = draft.pause.apps.filter((a) => a.path !== path);
      if (draft.pause.apps.length === 0) {
        draft.pause.enabled = false;
      }
    }
  }

  function setPauseMode(path: string, mode: "efficiency" | "suspend") {
    draft.pause.apps = draft.pause.apps.map((a) => (a.path === path ? { ...a, mode } : a));
  }

  async function onFailClosedToggle(checked: boolean) {
    failClosedChecked = checked;
    if (checked) {
      await bridge.acknowledgeFailClosed();
    }
  }

  async function onSetWizardPin() {
    if (pinPending || !view.editing) return;
    const attempt = ++pinAttemptSeq;
    const inputGen = ++pinInputGen;
    const beforeCount = view.setPinCount;
    const candidate = pinInput;
    pinInput = "";
    pinSaved = false;
    pinError = null;
    pinPending = true;
    try {
      const result = await bridge.setPin(candidate);
      if (attempt !== pinAttemptSeq || step !== 4) {
        return;
      }
      if (
        inputGen === pinInputGen &&
        view.editing &&
        result.lastPinOp?.kind === "succeeded" &&
        result.fieldError === null &&
        result.setPinCount > beforeCount
      ) {
        pinSaved = true;
        pinError = null;
        draft.unlock.softlock_pin_enabled = true;
        if (!draft.unlock.methods.includes("softlock_pin")) {
          draft.unlock.methods = [...draft.unlock.methods, "softlock_pin"];
        }
      } else if (result.lastPinOp?.kind !== "stale") {
        pinSaved = false;
        pinError =
          result.lastPinOp?.message ??
          (result.fieldError === "too-short"
            ? ui.pinTooShort
            : result.fieldError === "confirmation-needed"
              ? ui.confirmationNeeded
              : ui.serviceUnavailable);
      }
    } finally {
      if (attempt === pinAttemptSeq) {
        pinPending = false;
      }
    }
  }

  async function onStartTestLock() {
    observedLock = false;
    testLockStarted = true;
    testLockCompleted = false;
    await bridge.lock("App");
  }

  async function onCompleteWizard() {
    if (savePending || !view.editing) return;
    const attempt = ++saveAttemptSeq;
    saveError = null;
    savePending = true;
    try {
      const payload = cloneSettings(draft);
      payload.updates = { ...view.settings.updates };
      let res = await bridge.saveSettings(payload);
      if (attempt !== saveAttemptSeq || step !== TOTAL_STEPS || !view.editing) return;
      if (res.pendingConfirmation) {
        res = await bridge.confirmSensitiveChange(true);
        if (attempt !== saveAttemptSeq || step !== TOTAL_STEPS || !view.editing) return;
      }
      if (res.settingsSaved && res.lastSaveOp?.kind === "succeeded") {
        saveError = null;
        onFinish();
      } else {
        saveError =
          res.lastSaveOp?.message ||
          res.configErrors ||
          res.confirmError ||
          ui.configErrors;
      }
    } finally {
      if (attempt === saveAttemptSeq) {
        savePending = false;
      }
    }
  }

  function canAdvance(): boolean {
    if (step === 3) {
      return failClosedChecked && view.failClosedAcknowledged;
    }
    return step < TOTAL_STEPS;
  }

  function handleWizardKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !savePending && !pinPending) {
      event.preventDefault();
      (onCancel ?? onFinish)();
    }
  }
</script>

<svelte:window onkeydown={handleWizardKeydown} />

<section class="wizard" aria-labelledby="wizard-title" data-testid="setup-wizard">
  <header class="wizard-header">
    <div class="wizard-header-row">
      <h2 id="wizard-title">{product.productName} — {ui.wizardTitle}</h2>
      <button
        type="button"
        class="wizard-cancel-btn"
        disabled={savePending || pinPending}
        onclick={() => (onCancel ?? onFinish)()}
        data-testid="wizard-cancel"
      >
        {ui.confirmSensitiveCancel}
      </button>
    </div>
    <p class="wizard-progress" data-testid="wizard-progress">{stepLabel()}</p>
    <p class="hint">{ui.wizardChangeLater}</p>
  </header>

  {#if view.lockError}
    <p class="error" role="alert" data-testid="wizard-lock-error">{view.lockError}</p>
  {/if}

  <div class="wizard-body">
    {#if step === 1}
      <h3>{ui.wizardWelcomeHeading}</h3>
      <p>{product.productName}: {ui.wizardWelcomeIs}</p>
      <p>{ui.wizardWelcomeIsNot}</p>
    {:else if step === 2}
      <h3>{ui.wizardServiceHeading}</h3>
      <p>{serviceTransparency.intro}</p>
      {#each serviceTransparency.sections as section (section.id)}
        <h4>{section.heading}</h4>
        <p>{section.body}</p>
        {#if section.items.length > 0}
          <ul>
            {#each section.items as item}
              <li>{item}</li>
            {/each}
          </ul>
        {/if}
      {/each}
    {:else if step === 3}
      <h3>{ui.wizardFailClosedHeading}</h3>
      <p class="disclosure-box" data-testid="wizard-fail-closed-text">
        {serviceTransparency.failClosed}
      </p>
      <label class="checkbox-row">
        <input
          type="checkbox"
          checked={failClosedChecked}
          onchange={(e) => void onFailClosedToggle(e.currentTarget.checked)}
          data-testid="wizard-fail-closed-checkbox"
        />
        <span>{ui.wizardFailClosedAccept}</span>
      </label>
    {:else if step === 4}
      <h3>{ui.wizardUnlockHeading}</h3>
      <p data-testid="wizard-hello-status">
        {view.helloDetected === null ? ui.helloUnknown : view.helloDetected ? ui.wizardHelloDetected : ui.wizardHelloNotDetected}
      </p>
      <div class="field">
        <label for="wizard-pin">{ui.wizardOptionalPin}</label>
        <div class="inline-row">
          <input
            id="wizard-pin"
            type="password"
            bind:value={pinInput}
            oninput={() => {
              pinInputGen++;
              pinSaved = false;
              pinError = null;
            }}
            disabled={!view.editing || pinPending}
            data-testid="wizard-pin-input"
          />
          <button
            type="button"
            onclick={() => void onSetWizardPin()}
            disabled={!view.editing || pinPending}
            data-testid="wizard-set-pin"
          >
            {ui.setPin}
          </button>
        </div>
        {#if pinError}
          <p class="error" role="alert" data-testid="wizard-pin-error">{pinError}</p>
        {:else if view.fieldError === "too-short"}
          <p class="error" role="alert" data-testid="wizard-pin-error">{ui.pinTooShort}</p>
        {/if}
        {#if pinSaved}
          <p class="ok" role="status" data-testid="wizard-pin-saved">{ui.settingsSaved}</p>
        {/if}
      </div>
    {:else if step === 5}
      <h3>{ui.wizardHotkeyHeading}</h3>
      <div class="field">
        <label for="wizard-hotkey">{ui.hotkeyLabel}</label>
        <input
          id="wizard-hotkey"
          type="text"
          bind:value={draft.lock.hotkey}
          data-testid="wizard-hotkey"
        />
        <p class="hint">{ui.hotkeyHint}</p>
      </div>
    {:else if step === 6}
      <h3>{ui.wizardDisplayHeading}</h3>
      <fieldset>
        <legend>{ui.displayModeLegend}</legend>
        <label class="radio-row">
          <input
            type="radio"
            name="wizard-display"
            value="opaque"
            checked={draft.lock.display === "opaque"}
            onchange={() => (draft.lock.display = "opaque")}
            data-testid="wizard-display-opaque"
          />
          <span><strong>{ui.displayOpaque}</strong> — {ui.displayOpaqueDesc}</span>
        </label>
        <label class="radio-row">
          <input
            type="radio"
            name="wizard-display"
            value="dimmed"
            checked={draft.lock.display === "dimmed"}
            onchange={() => (draft.lock.display = "dimmed")}
            data-testid="wizard-display-dimmed"
          />
          <span><strong>{ui.displayDimmed}</strong> — {ui.displayDimmedDesc}</span>
        </label>
        <label class="radio-row">
          <input
            type="radio"
            name="wizard-display"
            value="transparent"
            checked={draft.lock.display === "transparent"}
            onchange={() => (draft.lock.display = "transparent")}
            data-testid="wizard-display-transparent"
          />
          <span><strong>{ui.displayTransparent}</strong> — {ui.displayTransparentDesc}</span>
        </label>
      </fieldset>
      {#if draft.lock.display === "dimmed"}
        <div class="field">
          <label for="wizard-dim-percent">{ui.dimPercentLabel}: {draft.lock.dim_percent}%</label>
          <input
            id="wizard-dim-percent"
            type="range"
            min="10"
            max="90"
            bind:value={draft.lock.dim_percent}
            data-testid="wizard-dim-percent"
          />
        </div>
      {/if}
      <div class="field">
        <label for="wizard-message">{ui.lockMessageLabel}</label>
        <input
          id="wizard-message"
          type="text"
          maxlength="200"
          placeholder={ui.lockMessagePlaceholder}
          bind:value={draft.lock.message}
          data-testid="wizard-message"
        />
      </div>
      <label class="checkbox-row">
        <input
          type="checkbox"
          bind:checked={draft.lock.show_clock}
          data-testid="wizard-show-clock"
        />
        <span>{ui.showClockLabel}</span>
      </label>
      <div class="preview-row">
        <button
          type="button"
          onclick={() => void bridge.openPreview(draft.lock)}
          data-testid="wizard-preview"
        >
          {ui.previewButton}
        </button>
        <span class="hint">{ui.previewHint}</span>
      </div>
    {:else if step === 7}
      <h3>{ui.wizardKeepAwakeHeading}</h3>
      <div class="field">
        <label for="wizard-battery-floor">{ui.batteryFloorLabel}</label>
        <input
          id="wizard-battery-floor"
          type="number"
          min="5"
          max="50"
          bind:value={draft.keep_awake.battery_floor_percent}
          data-testid="wizard-battery-floor"
        />
      </div>

      <div class="thermal-box" data-testid="wizard-thermal-status">
        <h4>{ui.heatSourcesHeading}</h4>
        {#if view.thermalSources.length > 0}
          <ul>
            {#each view.thermalSources as src}
              <li>{src}</li>
            {/each}
          </ul>
        {:else}
          <p>{bridge.kind === "fake" ? ui.heatNoSensors : ui.sensorUnknown}</p>
        {/if}
      </div>

      <label class="checkbox-row">
        <input
          type="checkbox"
          bind:checked={draft.network.keep_online}
          data-testid="wizard-keep-online"
        />
        <span>{ui.keepOnlineLabel}</span>
      </label>

      <div class="pause-picker" data-testid="wizard-pause-picker">
        <h4>{ui.pauseHeading}</h4>
        <p class="hint">{ui.wizardPauseOptional}</p>
        <label class="checkbox-row">
          <input
            type="checkbox"
            bind:checked={draft.pause.enabled}
            data-testid="wizard-pause-enabled"
          />
          <span>{ui.pauseEnabledLabel}</span>
        </label>
        {#each view.runningApps.filter((a) => a.suggested) as app (app.path)}
          <div class="app-row">
            <label class="checkbox-row">
              <input
                type="checkbox"
                checked={draft.pause.apps.some((a) => a.path === app.path)}
                onchange={(e) => togglePauseApp(app.path, e.currentTarget.checked)}
                data-testid={`wizard-pause-app-${slug(app.name)}`}
              />
              <span>{app.name}</span>
            </label>
            {#if draft.pause.apps.some((a) => a.path === app.path)}
              <select
                aria-label={`${app.name} pause mode`}
                value={draft.pause.apps.find((a) => a.path === app.path)?.mode ?? "efficiency"}
                onchange={(e) =>
                  setPauseMode(
                    app.path,
                    e.currentTarget.value as "efficiency" | "suspend",
                  )}
                data-testid={`wizard-pause-mode-${slug(app.name)}`}
              >
                <option value="efficiency">{ui.pauseModeEfficiency}</option>
                <option value="suspend">{ui.pauseModeSuspend}</option>
              </select>
            {/if}
          </div>
        {/each}
      </div>
    {:else if step === 8}
      <h3>{ui.wizardTakeoverHeading}</h3>
      <p>{ui.wizardTakeoverIntro}</p>
      <div class="takeover-item">
        <label class="checkbox-row">
          <input
            type="checkbox"
            bind:checked={draft.takeover.idle_lock}
            data-testid="wizard-takeover-idle"
          />
          <span><strong>{ui.wizardTakeoverIdle}</strong></span>
        </label>
        <p class="hint">{ui.wizardTakeoverIdleTradeoff}</p>
        {#if draft.takeover.idle_lock}
          <label class="field" style="margin-top: 0.4rem;">
            <span>Inactivity timeout (minutes)</span>
            <input
              type="number"
              min="1"
              max="240"
              bind:value={draft.takeover.idle_minutes}
              data-testid="wizard-takeover-idle-minutes"
              style="width: 6rem;"
            />
          </label>
        {/if}
      </div>
      <div class="takeover-item">
        <label class="checkbox-row">
          <input
            type="checkbox"
            bind:checked={draft.takeover.lid_close}
            data-testid="wizard-takeover-lid"
          />
          <span><strong>{ui.wizardTakeoverLid}</strong></span>
        </label>
        <p class="hint">{ui.wizardTakeoverLidTradeoff}</p>
      </div>
      <div class="takeover-item">
        <label class="checkbox-row">
          <input
            type="checkbox"
            checked={false}
            disabled
            data-testid="wizard-takeover-winl"
          />
          <span><strong>{ui.wizardTakeoverWinL}</strong> (Reserved by Windows)</span>
        </label>
        <p class="hint">
          Windows reserves Win+L at the system level while unlocked. Use your custom global shortcut
          ({draft.lock.hotkey}) to lock instantly instead.
        </p>
      </div>
    {:else if step === 9}
      <h3>{ui.wizardEncryptionHeading}</h3>
      {#if view.diskEncryption === "on"}
        <p class="ok" data-testid="wizard-encryption-status">{ui.wizardEncryptionOn}</p>
      {:else if view.diskEncryption === "off"}
        <p class="warn" role="alert" data-testid="wizard-encryption-status">
          {ui.wizardEncryptionOff}
        </p>
      {:else}
        <p class="hint" data-testid="wizard-encryption-status">
          {ui.wizardEncryptionUnknown}
        </p>
      {/if}
    {:else if step === 10}
      <h3>{ui.wizardTestLockHeading}</h3>
      <p>{ui.wizardTestLockIntro}</p>
      {#if view.state === "Locked"}
        <p class="warn" role="status" data-testid="wizard-test-lock-status">
          {ui.wizardTestLockActive}
        </p>
      {:else if testLockCompleted}
        <p class="ok" role="status" data-testid="wizard-test-lock-status">
          {ui.wizardTestLockDone}
        </p>
      {/if}
      <button
        type="button"
        disabled={!view.editing}
        onclick={() => void onStartTestLock()}
        data-testid="wizard-test-lock"
      >
        {ui.wizardTestLockStart}
      </button>
    {/if}
  </div>

  <footer class="wizard-footer">
    <button
      type="button"
      disabled={step === 1 || savePending || pinPending}
      onclick={() => goStep(step - 1)}
      data-testid="wizard-back"
    >
      {ui.wizardBack}
    </button>
    {#if step < TOTAL_STEPS}
      <button
        type="button"
        disabled={!canAdvance() || savePending || pinPending}
        onclick={() => goStep(step + 1)}
        data-testid="wizard-next"
      >
        {ui.wizardNext}
      </button>
    {:else}
      {#if saveError}
        <p class="error" role="alert" data-testid="wizard-save-error">{saveError}</p>
      {/if}
      <button
        type="button"
        disabled={!view.editing || savePending}
        onclick={() => void onCompleteWizard()}
        data-testid="wizard-finish"
      >
        {ui.wizardFinish}
      </button>
    {/if}
  </footer>
</section>

<style>
  .wizard {
    max-width: 720px;
    margin: 0 auto;
    padding: 1.5rem;
    background: #141821;
    color: #f4f6fa;
    border: 1px solid #2b3344;
    border-radius: 10px;
  }
  .wizard-header h2 {
    margin: 0 0 0.25rem;
    font-size: 1.4rem;
  }
  .wizard-progress {
    font-weight: 600;
    color: #93c5fd;
    margin: 0 0 0.25rem;
  }
  .wizard-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }
  .wizard-cancel-btn {
    padding: 0.35rem 0.85rem;
    min-height: 32px;
    border-radius: 6px;
    border: 1px solid #3c465c;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .wizard-cancel-btn:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.08);
  }
  .wizard-body {
    margin: 1.25rem 0;
  }
  .wizard-body h3 {
    margin: 0 0 0.75rem;
    font-size: 1.2rem;
  }
  .wizard-body h4 {
    margin: 0.75rem 0 0.25rem;
    font-size: 1rem;
  }
  .wizard-footer {
    display: flex;
    justify-content: space-between;
    gap: 0.75rem;
    padding-top: 1rem;
    border-top: 1px solid #2b3344;
  }
  .disclosure-box {
    padding: 0.75rem 1rem;
    background: #1e2433;
    border-left: 4px solid #f59e0b;
    border-radius: 4px;
  }
  .field {
    margin: 0.75rem 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .inline-row,
  .preview-row,
  .app-row {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    flex-wrap: wrap;
  }
  .checkbox-row,
  .radio-row {
    display: flex;
    align-items: flex-start;
    gap: 0.5rem;
    margin: 0.4rem 0;
  }
  .thermal-box,
  .pause-picker {
    margin: 0.9rem 0;
    padding: 0.75rem;
    background: #1a202c;
    border: 1px solid #2b3344;
    border-radius: 6px;
  }
  .takeover-item {
    margin: 0.6rem 0;
  }
  .hint {
    color: #cbd5e1;
    font-size: 0.9rem;
    margin: 0.2rem 0;
  }
  .ok {
    color: #86efac;
  }
  .warn {
    color: #fde047;
    background: #2b2410;
    padding: 0.6rem 0.75rem;
    border-radius: 6px;
  }
  .error {
    color: #fca5a5;
    background: #2d1418;
    padding: 0.6rem 0.75rem;
    border-radius: 6px;
  }
  button {
    padding: 0.5rem 1rem;
    background: #2563eb;
    color: #ffffff;
    border: none;
    border-radius: 6px;
    cursor: pointer;
    font-weight: 600;
  }
  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  input[type="text"],
  input[type="password"],
  input[type="number"],
  select {
    padding: 0.4rem 0.6rem;
    background: #0f131b;
    color: #f4f6fa;
    border: 1px solid #475569;
    border-radius: 4px;
  }
  fieldset {
    border: 1px solid #2b3344;
    border-radius: 6px;
    padding: 0.75rem;
    margin: 0.75rem 0;
  }
</style>
