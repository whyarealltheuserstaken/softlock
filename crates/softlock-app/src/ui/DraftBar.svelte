<script lang="ts">
  import { untrack } from "svelte";
  import Button from "./Button.svelte";

  let {
    discard,
    apply,
    blocked = "",
    pending = false,
    attention = 0,
    attentionMessage = "Save or reset your changes before switching pages.",
  }: {
    discard: () => void;
    apply: () => void;
    blocked?: string;
    pending?: boolean;
    attention?: number;
    attentionMessage?: string;
  } = $props();

  let shaking = $state(false);
  let nudged = $state(false);
  let barEl: HTMLDivElement | undefined;
  let lastAttention = 0;
  let shakeTimer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    const count = attention;
    if (count > untrack(() => lastAttention)) {
      lastAttention = count;
      nudged = true;
      shaking = false;
      requestAnimationFrame(() => {
        shaking = true;
        barEl?.scrollIntoView({ block: "nearest", behavior: "smooth" });
      });
      if (shakeTimer) clearTimeout(shakeTimer);
      shakeTimer = setTimeout(() => {
        shaking = false;
      }, 900);
    } else if (count === 0) {
      lastAttention = 0;
      nudged = false;
      shaking = false;
    }
    return () => {
      if (shakeTimer) {
        clearTimeout(shakeTimer);
        shakeTimer = null;
      }
    };
  });
</script>

<div
  bind:this={barEl}
  class="sl-draft"
  class:sl-draft-shake={shaking}
  data-testid="unsaved-bar"
  data-attention={shaking ? "true" : "false"}
  role="region"
  aria-label="Unsaved changes"
>
  <div class="sl-draft-copy">
    <strong class="sl-draft-title">Careful — you have unsaved changes!</strong>
    {#if nudged && !blocked}
      <small class="sl-draft-nudge" role="status">{attentionMessage}</small>
    {/if}
  </div>
  <div class="sl-draft-actions">
    <Button disabled={pending} onclick={discard}>Reset</Button>
    <Button primary disabled={!!blocked} {pending} onclick={apply}>
      {pending ? "Saving…" : "Save Changes"}
    </Button>
  </div>
  {#if blocked}
    <small class="sl-draft-blocked">{blocked}</small>
  {/if}
</div>

<style>
  .sl-draft {
    position: sticky;
    bottom: 16px;
    z-index: 40;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 14px;
    padding: 12px 16px;
    margin-top: 24px;
    background: var(--bg-grouped);
    background: color-mix(in srgb, var(--bg-grouped) 94%, var(--bg-cell));
    border: 1px solid var(--edge);
    border-radius: 10px;
    box-shadow:
      0 12px 32px rgba(0, 0, 0, 0.24),
      0 2px 8px rgba(0, 0, 0, 0.14);
    backdrop-filter: blur(12px);
    animation: sl-draft-enter 180ms cubic-bezier(0.2, 0.9, 0.2, 1) both;
    transition:
      background-color 180ms ease,
      border-color 180ms ease,
      box-shadow 180ms ease;
  }

  .sl-draft.sl-draft-shake {
    border-color: var(--bad);
    background: color-mix(in srgb, var(--bad) 16%, var(--bg-grouped));
    box-shadow:
      0 0 0 2px color-mix(in srgb, var(--bad) 35%, transparent),
      0 14px 36px rgba(0, 0, 0, 0.28);
    animation: sl-draft-shake 420ms cubic-bezier(0.36, 0.07, 0.19, 0.97) both;
  }

  .sl-draft-copy {
    margin-right: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .sl-draft-title {
    color: var(--label);
    font-size: 0.9375rem;
  }

  .sl-draft-nudge {
    font-size: var(--text-meta, 0.8125rem);
    color: var(--bad);
    font-weight: 500;
  }

  .sl-draft-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .sl-draft-blocked {
    width: 100%;
    font-size: var(--text-meta, 0.84375rem);
    color: var(--label-2);
  }

  @keyframes sl-draft-enter {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @keyframes sl-draft-shake {
    0%, 100% {
      transform: translateX(0);
    }
    15%, 45%, 75% {
      transform: translateX(-7px);
    }
    30%, 60%, 90% {
      transform: translateX(7px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .sl-draft,
    .sl-draft.sl-draft-shake {
      animation: none;
    }
  }

  @media (forced-colors: active) {
    .sl-draft {
      box-shadow: none;
      backdrop-filter: none;
      border: 2px solid ButtonText;
    }
    .sl-draft.sl-draft-shake {
      border-color: Highlight;
    }
  }
</style>
