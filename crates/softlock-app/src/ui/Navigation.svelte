<script lang="ts" generics="T extends string">
  import Icon from "./Icon.svelte";
  import type { NavItemMeta } from "./types";

  let {
    items,
    current,
    go,
    meta,
    ariaLabel = "Destinations",
  }: {
    items: readonly T[];
    current: T;
    go: (value: T) => void;
    meta?: Partial<Record<T, NavItemMeta>>;
    ariaLabel?: string;
  } = $props();
</script>

<nav class="sl-nav" aria-label={ariaLabel}>
  {#each items as item, idx}
    {@const info = meta?.[item]}
    {@const prevGroup = idx > 0 ? meta?.[items[idx - 1]]?.group : undefined}
    {#if info?.group && info.group !== prevGroup}
      <div class="sl-nav-group" class:sl-nav-group-first={idx === 0} aria-hidden="true">
        {info.group}
      </div>
    {/if}
    <button
      type="button"
      class="sl-nav-item"
      title={info?.subtitle}
      aria-current={item === current ? "page" : undefined}
      onclick={() => go(item)}
    >
      {#if info?.icon}
        <span class="sl-nav-icon">
          <Icon name={info.icon} size={17} />
        </span>
      {/if}
      <span class="sl-nav-copy">
        <span class="sl-nav-label">{item}</span>
        {#if info?.subtitle}
          <small class="sl-nav-sub" aria-hidden="true">{info.subtitle}</small>
        {/if}
      </span>
    </button>
  {/each}
</nav>

<style>
  .sl-nav {
    display: grid;
    gap: 4px;
    padding: 12px;
    background: var(--bg-grouped);
    align-content: start;
  }

  .sl-nav-group {
    font-size: 0.6875rem;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--label-2);
    padding: 10px 10px 4px;
  }

  .sl-nav-group-first {
    padding-top: 2px;
  }

  .sl-nav-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    background: transparent;
    color: var(--label);
    text-align: left;
    border: 0;
    border-radius: var(--radius-control, 6px);
    padding: 8px 10px;
    font: 400 var(--text-body, 0.9375rem) / 1.25 var(--font-ui, "Segoe UI Variable", "Segoe UI", sans-serif);
    min-height: 44px;
    cursor: pointer;
    overflow-wrap: normal;
    word-break: normal;
  }

  .sl-nav-icon {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--label-2);
  }

  .sl-nav-item[aria-current="page"] .sl-nav-icon {
    color: var(--accent);
  }

  .sl-nav-copy {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .sl-nav-label {
    font-weight: 500;
    line-height: 1.25;
  }

  .sl-nav-sub {
    font-size: 0.75rem;
    line-height: 1.25;
    color: var(--label-2);
    font-weight: 400;
  }

  .sl-nav-item:hover {
    background: var(--selected);
  }

  .sl-nav-item[aria-current="page"] {
    background: var(--selected);
    box-shadow: inset 3px 0 var(--accent);
  }

  .sl-nav-item[aria-current="page"] .sl-nav-label {
    font-weight: 600;
  }

  @media (prefers-reduced-motion: no-preference) {
    .sl-nav-item {
      transition: background-color 100ms ease-out;
    }
  }

  @media (forced-colors: active) {
    .sl-nav-item[aria-current="page"] {
      border-inline-start: 3px solid Highlight;
    }
  }
</style>
