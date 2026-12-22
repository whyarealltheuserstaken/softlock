<script lang="ts">
  export type IconName =
    | "check"
    | "warn"
    | "error"
    | "info"
    | "lock"
    | "menu"
    | "shield";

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
  {/if}
</svg>

<style>
  .sl-icon {
    flex: none;
    display: inline-block;
    vertical-align: middle;
  }
</style>
