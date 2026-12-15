<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    label,
    description = "",
    children,
  }: {
    label: string;
    description?: string;
    children: Snippet;
  } = $props();
</script>

<div class="sl-row">
  <div class="sl-row-copy">
    <span class="sl-row-label">{label}</span>
    {#if description}
      <small class="sl-row-desc">{description}</small>
    {/if}
  </div>
  <div class="sl-row-control">
    {@render children()}
  </div>
</div>

<style>
  .sl-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
    min-height: 50px;
    border-bottom: 1px solid var(--line);
    padding: 12px 0;
  }

  .sl-row-copy {
    flex: 1 1 250px;
    min-width: 0;
  }

  .sl-row-label {
    display: block;
    color: var(--label);
    font-weight: 400;
  }

  .sl-row-desc {
    display: block;
    font-size: var(--text-meta, 0.84375rem);
    color: var(--label-2);
    margin-top: 2px;
  }

  .sl-row-control {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 100%;
  }

  @media (max-width: 510px) {
    .sl-row {
      align-items: flex-start;
    }
    .sl-row-control {
      width: 100%;
    }
  }
</style>
