<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    children,
    onclick,
    primary = false,
    variant,
    disabled = false,
    pending = false,
    type = "button",
    ariaLabel,
    testId,
  }: {
    children: Snippet;
    onclick?: () => void;
    primary?: boolean;
    variant?: "primary" | "secondary" | "tertiary" | "destructive";
    disabled?: boolean;
    pending?: boolean;
    type?: "button" | "submit" | "reset";
    ariaLabel?: string;
    testId?: string;
  } = $props();

  let effectiveVariant = $derived(variant ?? (primary ? "primary" : "secondary"));
  let isPrimary = $derived(effectiveVariant === "primary" && !disabled && !pending);
  let isDestructive = $derived(effectiveVariant === "destructive" && !disabled && !pending);
  let isTertiary = $derived(effectiveVariant === "tertiary");
</script>

<button
  {type}
  class="sl-btn"
  class:primary={isPrimary}
  class:destructive={isDestructive}
  class:tertiary={isTertiary}
  disabled={disabled || pending}
  aria-busy={pending}
  aria-label={ariaLabel}
  data-testid={testId}
  {onclick}
>
  {@render children()}
</button>

<style>
  .sl-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2, 8px);
    max-width: 100%;
    color: var(--label);
    background: var(--bg-cell);
    padding: 6px 14px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    min-height: 36px;
    min-width: 36px;
    font: 600 var(--text-body, 0.9375rem) / 1.3 var(--font-ui, "Segoe UI Variable", "Segoe UI", sans-serif);
    cursor: pointer;
    text-align: center;
  }

  .sl-btn:enabled:hover {
    background: var(--selected);
  }

  .sl-btn:enabled:active {
    box-shadow: inset 0 0 0 2px var(--edge);
  }

  .sl-btn.primary,
  .sl-btn.primary:enabled:hover {
    background: var(--accent);
    color: var(--on);
    border-color: var(--accent);
    min-height: 40px;
  }

  .sl-btn.primary:enabled:hover {
    text-decoration: underline;
  }

  .sl-btn.destructive {
    color: var(--bad);
    border-color: var(--bad);
  }

  .sl-btn.destructive:enabled:hover {
    background: var(--selected);
    text-decoration: underline;
  }

  .sl-btn.tertiary {
    border-color: transparent;
    background: transparent;
    color: var(--accent);
    padding-inline: 8px;
  }

  .sl-btn.tertiary:enabled:hover {
    background: var(--selected);
    text-decoration: underline;
  }

  .sl-btn:disabled {
    cursor: default;
    background: var(--bg-grouped);
    color: var(--label-2);
    border-color: var(--line);
  }

  @media (prefers-reduced-motion: no-preference) {
    .sl-btn {
      transition: background-color 100ms ease-out;
    }
  }

  @media (max-width: 719px) {
    .sl-btn,
    .sl-btn.primary {
      min-height: 44px;
    }
  }

  @media (forced-colors: active) {
    .sl-btn {
      border-color: ButtonText;
    }
    .sl-btn.primary {
      background: Highlight;
      color: HighlightText;
      border-color: Highlight;
    }
  }
</style>
