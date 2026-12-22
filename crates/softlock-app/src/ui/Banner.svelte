<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import type { UiTone } from "./types";

  let {
    tone = "accent",
    title,
    message = "",
    live = false,
    assertive = false,
    actions,
  }: {
    tone?: UiTone;
    title: string;
    message?: string;
    live?: boolean;
    assertive?: boolean;
    actions?: Snippet;
  } = $props();

  const iconByTone: Record<UiTone, IconName> = {
    accent: "info",
    good: "check",
    warn: "warn",
    bad: "error",
  };
</script>

<div
  class="sl-banner"
  role={assertive ? "alert" : live ? "status" : undefined}
  style:--banner-accent={"var(--" + tone + ")"}
>
  <div class="sl-banner-icon">
    <Icon name={iconByTone[tone]} size={18} />
  </div>
  <div class="sl-banner-copy">
    <strong>{title}</strong>
    {#if message}
      <p>{message}</p>
    {/if}
  </div>
  {#if actions}
    <div class="sl-banner-actions">
      {@render actions()}
    </div>
  {/if}
</div>

<style>
  .sl-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 16px;
    margin: 12px 0 18px;
    background: var(--bg-grouped);
    border: 1px solid var(--line);
    border-inline-start: 4px solid var(--banner-accent, var(--accent));
    border-radius: var(--radius-control, 5px);
  }

  .sl-banner-icon {
    color: var(--banner-accent, var(--accent));
    padding-top: 2px;
  }

  .sl-banner-copy {
    flex: 1 1 220px;
    min-width: 0;
  }

  .sl-banner-copy strong {
    display: block;
    color: var(--label);
    font-weight: 600;
  }

  .sl-banner-copy p {
    margin: 4px 0 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-banner-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }

  @media (forced-colors: active) {
    .sl-banner {
      border-color: CanvasText;
      border-inline-start-color: Highlight;
    }
  }
</style>
