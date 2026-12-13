<script lang="ts">
  import product from "../../strings/product-name.json";
  import Banner from "../Banner.svelte";
  import Button from "../Button.svelte";
  import type { HomeViewModel } from "../types";

  let {
    model,
    onStart,
    onDefaultOsLock,
    onNavigateSecondary,
    onResolveConflict,
  }: {
    model: HomeViewModel;
    onStart?: () => void;
    onDefaultOsLock?: () => void;
    onNavigateSecondary?: (route: "Readiness" | "Recovery") => void;
    onResolveConflict?: () => void;
  } = $props();

  let hasStatusBanner = $derived(
    model.status.state === "unknown" ||
      model.status.state === "error" ||
      model.status.state === "loading" ||
      Boolean(model.hasConflict),
  );

  let showDistinctBlockedReason = $derived(
    !model.canStart &&
      Boolean(model.startBlockedReason) &&
      !hasStatusBanner &&
      model.startBlockedReason !== model.status.detail,
  );
</script>

<div class="sl-home">
  <h2 class="sl-home-headline">{model.status.headline}</h2>

  {#if model.status.state === "unknown" || model.status.state === "error"}
    <Banner
      tone={model.status.state === "error" ? "bad" : "warn"}
      title={model.status.label}
      message={model.status.detail}
      assertive={model.status.state === "error"}
    />
  {:else if model.status.state === "loading"}
    <Banner
      tone="accent"
      title={model.status.label}
      message={model.status.detail}
    />
  {:else if model.hasConflict}
    <Banner
      tone="warn"
      title="Configuration conflict"
      message={model.status.detail || "Resolve incoming changes before starting protection or running setup."}
    >
      {#snippet actions()}
        {#if onResolveConflict}
          <Button onclick={onResolveConflict}>Compare revisions</Button>
        {/if}
      {/snippet}
    </Banner>
  {:else if model.status.detail}
    <p class="sl-home-detail">{model.status.detail}</p>
  {/if}

  <div class="sl-home-actions">
    <Button
      primary
      disabled={!model.canStart || !onStart}
      pending={model.startPending}
      onclick={() => onStart?.()}
    >
      Start {product.productName}
    </Button>
    <Button
      disabled={!model.canDefaultOsLock || !onDefaultOsLock}
      onclick={() => onDefaultOsLock?.()}
    >
      Default OS Lock
    </Button>
    <Button
      disabled={!onNavigateSecondary}
      onclick={() => onNavigateSecondary?.(model.secondaryRoute)}
    >
      {model.secondaryLabel}
    </Button>
  </div>

  {#if showDistinctBlockedReason}
    <p class="sl-home-blocked">{model.startBlockedReason}</p>
  {/if}

  <div class="sl-paired-views">
    <section class="sl-paired-card">
      <h3>At the desk</h3>
      <div
        class="sl-scene"
        style:background={model.appearance.displayMode === "Opaque"
          ? model.appearance.backgroundColor
          : "var(--scene-bg)"}
      >
        <strong class="sl-scene-plate">{model.appearance.displayMode}</strong>
      </div>
      <p>
        {model.appearance.displayMode === "Opaque"
          ? "Desktop hidden behind an opaque cover while physical input is blocked."
          : "Desktop content may remain visible to people nearby while physical input is blocked."}
      </p>
    </section>

    <section class="sl-paired-card">
      <h3>Compatible software</h3>
      <div class="sl-workspace" aria-hidden="true">
        <svg viewBox="0 0 280 126" width="100%">
          <rect x="20" y="12" width="240" height="104" rx="4" fill="#ffffff" />
          <path d="M20 30H260 M74 30V116" stroke="#b3c2dc" />
          <path
            d="M33 48h28m-28 12h18m-18 12h20M88 46h88m-88 10h120"
            stroke="#7990ac"
            stroke-width="4"
          />
          <path
            d="M88 100l32-24 32 13 32-20 24 9 32-11"
            fill="none"
            stroke="#164fa1"
            stroke-width="4"
          />
        </svg>
      </div>
      <p>
        Your signed-in desktop stays available to trusted software. Capture and control vary by
        tool; verify before stepping away.
      </p>
    </section>
  </div>
</div>

<style>
  .sl-home-headline {
    margin: 0 0 8px;
    font-size: var(--text-section, 1.125rem);
    font-weight: 600;
    color: var(--label);
  }

  .sl-home-detail,
  .sl-home-blocked {
    margin: 0 0 14px;
    color: var(--label-2);
  }

  .sl-home-blocked {
    font-size: var(--text-meta, 0.84375rem);
    margin-top: 8px;
  }

  .sl-home-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin: 12px 0 8px;
  }

  .sl-paired-views {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
    margin-top: 24px;
  }

  .sl-paired-card h3 {
    margin: 0 0 8px;
    font-size: 1rem;
    font-weight: 600;
    color: var(--label);
  }

  .sl-paired-card p {
    margin: 8px 0 0;
    color: var(--label-2);
    font-size: var(--text-meta, 0.84375rem);
  }

  .sl-scene,
  .sl-workspace {
    height: clamp(150px, 13vw, 196px);
    display: grid;
    place-items: center;
    border-radius: var(--radius-display, 6px);
    padding: 12px;
    border: 1px solid var(--line);
    overflow: hidden;
  }

  .sl-scene {
    background: var(--scene-bg, #101d31);
    color: var(--scene-fg, #ffffff);
    text-align: center;
  }

  .sl-scene-plate {
    background: #101d31;
    color: #ffffff;
    padding: 8px 14px;
    border-radius: var(--radius-control, 5px);
  }

  .sl-workspace {
    background: var(--workspace-bg, #c5dcfa);
  }

  .sl-workspace svg {
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  @media (max-width: 510px) {
    .sl-paired-views {
      grid-template-columns: 1fr;
    }
  }
</style>
