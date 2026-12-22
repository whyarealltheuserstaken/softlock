<script lang="ts" generics="T extends string">
  let {
    items,
    current,
    go,
    ariaLabel = "Destinations",
  }: {
    items: readonly T[];
    current: T;
    go: (value: T) => void;
    ariaLabel?: string;
  } = $props();
</script>

<nav class="sl-nav" aria-label={ariaLabel}>
  {#each items as item}
    <button
      type="button"
      class="sl-nav-item"
      aria-current={item === current ? "page" : undefined}
      onclick={() => go(item)}
    >
      {item}
    </button>
  {/each}
</nav>

<style>
  .sl-nav {
    display: grid;
    gap: 6px;
    padding: 16px;
    background: var(--bg-grouped);
    align-content: start;
  }

  .sl-nav-item {
    width: 100%;
    background: transparent;
    color: var(--label);
    text-align: left;
    border: 0;
    border-radius: var(--radius-control, 5px);
    padding: 8px 12px;
    font: 400 var(--text-body, 0.9375rem) / 1.3 var(--font-ui, "Segoe UI Variable", "Segoe UI", sans-serif);
    min-height: 40px;
    cursor: pointer;
    overflow-wrap: normal;
    word-break: normal;
  }

  .sl-nav-item:hover {
    background: var(--selected);
  }

  .sl-nav-item[aria-current="page"] {
    background: var(--selected);
    font-weight: 600;
    box-shadow: inset 3px 0 var(--accent);
  }

  @media (prefers-reduced-motion: no-preference) {
    .sl-nav-item {
      transition: background-color 100ms ease-out;
    }
  }

  @media (max-width: 719px) {
    .sl-nav-item {
      min-height: 44px;
    }
  }

  @media (forced-colors: active) {
    .sl-nav-item[aria-current="page"] {
      border-inline-start: 3px solid Highlight;
    }
  }
</style>
