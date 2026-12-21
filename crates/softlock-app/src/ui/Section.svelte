<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    description = "",
    children,
  }: {
    title: string;
    description?: string;
    children: Snippet;
  } = $props();
</script>

<section class="sl-section">
  <header class="sl-section-head">
    <h2>{title}</h2>
    {#if description}
      <p>{description}</p>
    {/if}
  </header>
  <div class="sl-section-body">
    {@render children()}
  </div>
</section>

<style>
  .sl-section {
    margin-top: 24px;
  }

  .sl-section:first-child {
    margin-top: 0;
  }

  .sl-section-head {
    margin-bottom: 8px;
  }

  .sl-section-head h2 {
    margin: 0 0 4px;
    font-size: var(--text-section, 1.125rem);
    font-weight: 600;
    line-height: 1.33;
    color: var(--label);
  }

  .sl-section-head p {
    margin: 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-section-body {
    border-top: 1px solid var(--line);
  }
</style>
