<script lang="ts">
  import Button from "./Button.svelte";

  let {
    discard,
    apply,
    blocked = "",
    pending = false,
  }: {
    discard: () => void;
    apply: () => void;
    blocked?: string;
    pending?: boolean;
  } = $props();
</script>

<div class="sl-draft" role="region" aria-label="Unsaved changes">
  <strong class="sl-draft-title">Unsaved changes</strong>
  <div class="sl-draft-actions">
    <Button disabled={pending} onclick={discard}>Discard</Button>
    <Button primary disabled={!!blocked} {pending} onclick={apply}>
      {pending ? "Applying…" : "Apply changes"}
    </Button>
  </div>
  {#if blocked}
    <small class="sl-draft-blocked">{blocked}</small>
  {/if}
</div>

<style>
  .sl-draft {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 14px;
    padding: 16px;
    margin-top: 24px;
    background: var(--bg-grouped);
    border-top: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
  }

  .sl-draft-title {
    margin-right: auto;
    color: var(--label);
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
</style>
