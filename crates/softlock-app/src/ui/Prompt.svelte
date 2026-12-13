<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "./Button.svelte";

  export interface PromptCloseOptions {
    restoreFocus?: boolean;
    onClosed?: () => void;
  }

  let {
    title,
    cancelLabel = "Cancel",
    children,
    onclose,
  }: {
    title: string;
    cancelLabel?: string;
    children: Snippet;
    onclose?: () => void;
  } = $props();

  let el: HTMLDialogElement;
  let invoker: HTMLElement | null = null;
  let restoreFocusOnClose = true;
  let pendingAfterClose: (() => void) | null = null;

  export function show() {
    if (document.activeElement instanceof HTMLElement) {
      invoker = document.activeElement;
    }
    restoreFocusOnClose = true;
    pendingAfterClose = null;
    if (!el.open) {
      el.showModal();
    }
  }

  export function close(options?: PromptCloseOptions) {
    restoreFocusOnClose = options?.restoreFocus ?? true;
    pendingAfterClose = options?.onClosed ?? null;
    if (el.open) {
      el.close();
    } else if (pendingAfterClose) {
      const cb = pendingAfterClose;
      pendingAfterClose = null;
      cb();
    }
  }

  function handleClose() {
    const shouldRestore = restoreFocusOnClose;
    const afterClose = pendingAfterClose;
    restoreFocusOnClose = true;
    pendingAfterClose = null;
    onclose?.();
    const target = invoker;
    invoker = null;
    if (afterClose) {
      afterClose();
    } else if (shouldRestore && target && target.isConnected && document.activeElement !== target) {
      target.focus();
    }
  }
</script>

<dialog class="sl-dialog" onclose={handleClose} bind:this={el} aria-label={title}>
  <div class="sl-dialog-header">
    <h2>{title}</h2>
    <Button onclick={() => close()}>{cancelLabel}</Button>
  </div>
  <div class="sl-dialog-body">
    {@render children()}
  </div>
</dialog>

<style>
  .sl-dialog {
    padding: var(--space-6, 24px);
    width: min(460px, 92vw);
    border: 1px solid var(--line);
    border-radius: var(--radius-dialog, 8px);
    color: var(--label);
    background: var(--bg-cell);
    box-shadow: var(--shadow-dialog, 0 12px 32px rgba(0, 0, 0, 0.14));
  }

  .sl-dialog::backdrop {
    background: var(--backdrop, rgba(6, 20, 39, 0.44));
  }

  .sl-dialog-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 16px;
  }

  .sl-dialog-header h2 {
    margin: 0;
    font-size: var(--text-section, 1.125rem);
    font-weight: 600;
    color: var(--label);
  }

  .sl-dialog-body {
    display: grid;
    gap: 12px;
  }

  @media (forced-colors: active) {
    .sl-dialog {
      border: 2px solid CanvasText;
    }
  }
</style>
