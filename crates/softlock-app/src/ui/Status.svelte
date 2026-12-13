<script lang="ts">
  import Icon, { type IconName } from "./Icon.svelte";
  import type { UiTone } from "./types";

  let {
    label,
    tone = "accent",
    showIcon = true,
    live = true,
  }: {
    label: string;
    tone?: UiTone;
    showIcon?: boolean;
    live?: boolean;
  } = $props();

  const iconByTone: Record<UiTone, IconName> = {
    accent: "info",
    good: "check",
    warn: "warn",
    bad: "error",
  };
</script>

<strong
  class="sl-status"
  role={live ? "status" : undefined}
  style:color={"var(--" + tone + ")"}
>
  {#if showIcon}
    <Icon name={iconByTone[tone]} size={16} />
  {/if}
  <span>{label}</span>
</strong>

<style>
  .sl-status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    line-height: 1.3;
  }
</style>
