<script lang="ts">
  export type IconName =
    | "check"
    | "warn"
    | "error"
    | "info"
    | "lock"
    | "menu"
    | "shield"
    | "monitor"
    | "key"
    | "bolt"
    | "pause"
    | "sliders"
    | "download";

  let { name, size = 18 }: { name: IconName; size?: number } = $props();
</script>

<svg
  class="sl-icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.7"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  focusable="false"
>
  {#if name === "check"}
    <circle cx="12" cy="12" r="9" />
    <path d="M8.5 12.5 11 15l4.5-5.5" />
  {:else if name === "warn"}
    <path d="M12 4 3.5 19h17L12 4Z" />
    <path d="M12 10v4.2" />
    <circle cx="12" cy="16.8" r="0.7" fill="currentColor" stroke="none" />
  {:else if name === "error"}
    <circle cx="12" cy="12" r="9" />
    <path d="m9 9 6 6m0-6-6 6" />
  {:else if name === "info"}
    <circle cx="12" cy="12" r="9" />
    <path d="M12 11v5" />
    <circle cx="12" cy="8" r="0.7" fill="currentColor" stroke="none" />
  {:else if name === "lock"}
    <rect x="5" y="11" width="14" height="9" rx="2" />
    <path d="M8 11V8a4 4 0 0 1 8 0v3" />
  {:else if name === "menu"}
    <path d="M4 7h16M4 12h16M4 17h16" />
  {:else if name === "shield"}
    <path d="M12 3 5 6v6c0 4.5 3 7.8 7 9 4-1.2 7-4.5 7-9V6l-7-3Z" />
  {:else if name === "monitor"}
    <rect x="3" y="4" width="18" height="12" rx="2" />
    <path d="M8 20h8M12 16v4" />
  {:else if name === "key"}
    <circle cx="8" cy="14" r="4" />
    <path d="m11 11 8-8m-3 3 2.5 2.5M16 6l2.5 2.5" />
  {:else if name === "bolt"}
    <path d="M13 3 4.5 14h6.5l-1 7 8.5-11H12l1-7Z" />
  {:else if name === "pause"}
    <circle cx="12" cy="12" r="9" />
    <path d="M10 9v6M14 9v6" />
  {:else if name === "sliders"}
    <path d="M4 7h16M4 12h16M4 17h16" />
    <circle cx="9" cy="7" r="2" fill="var(--bg-grouped, #fff)" />
    <circle cx="15" cy="12" r="2" fill="var(--bg-grouped, #fff)" />
    <circle cx="11" cy="17" r="2" fill="var(--bg-grouped, #fff)" />
  {:else if name === "download"}
    <path d="M12 4v11m0 0-4-4m4 4 4-4M5 19h14" />
  {/if}
</svg>

<style>
  .sl-icon {
    flex: none;
    display: inline-block;
    vertical-align: middle;
  }
</style>
