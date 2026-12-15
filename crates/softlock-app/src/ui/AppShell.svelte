<script lang="ts" generics="T extends string">
  import { tick, type Snippet } from "svelte";
  import product from "../strings/product-name.json";
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";
  import Navigation from "./Navigation.svelte";
  import Prompt from "./Prompt.svelte";
  import Status from "./Status.svelte";
  import type { UiTone } from "./types";

  let {
    routes,
    current,
    headingTitle,
    statusLabel,
    statusTone = "accent",
    onNavigate,
    headerActions,
    children,
    footer,
  }: {
    routes: readonly T[];
    current: T;
    headingTitle?: string;
    statusLabel: string;
    statusTone?: UiTone;
    onNavigate: (route: T) => void;
    headerActions?: Snippet;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  let menuModal: Prompt;
  let headingEl: HTMLHeadingElement;

  export async function focusHeading() {
    await tick();
    headingEl?.focus();
  }

  function navigateTo(route: T) {
    onNavigate(route);
    menuModal.close({
      restoreFocus: false,
      onClosed: () => {
        void focusHeading();
      },
    });
  }
</script>

<div class="sl-ui sl-shell-root">
  <a href="#sl-content" class="sl-skip">Skip to content</a>

  <div class="sl-shell">
    <aside class="sl-rail" aria-label={product.productName}>
      <div class="sl-brand">
        <Icon name="shield" size={20} />
        <strong>{product.productName}</strong>
      </div>
      <Navigation items={routes} {current} go={navigateTo} />
    </aside>

    <main id="sl-content" class="sl-main" tabindex="-1">
      <div class="sl-topbar">
        <div class="sl-mobile-menu">
          <Button onclick={() => menuModal.show()} ariaLabel="Open navigation menu">
            <Icon name="menu" size={16} />
            <span>Menu</span>
          </Button>
        </div>
        <Status label={statusLabel} tone={statusTone} />
        {#if headerActions}
          <div class="sl-topbar-actions">
            {@render headerActions()}
          </div>
        {/if}
      </div>

      <h1 class="sl-page-title" bind:this={headingEl} tabindex="-1">
        {headingTitle ?? current}
      </h1>

      <div class="sl-content">
        {@render children()}
      </div>

      {#if footer}
        <div class="sl-footer">
          {@render footer()}
        </div>
      {/if}
    </main>
  </div>

  <Prompt bind:this={menuModal} title="Menu" cancelLabel="Close">
    <Navigation items={routes} {current} go={navigateTo} ariaLabel="Compact navigation" />
  </Prompt>
</div>

<style>
  .sl-shell-root {
    min-height: 100vh;
    background: var(--bg-cell);
    color: var(--label);
    container-type: inline-size;
  }

  .sl-skip {
    position: absolute;
    left: -100vw;
    top: 8px;
    z-index: 50;
    padding: 8px 12px;
    background: var(--bg-cell);
    color: var(--accent);
    border: 1px solid var(--accent);
    border-radius: var(--radius-control, 5px);
    font-weight: 600;
    text-decoration: none;
  }

  .sl-skip:focus {
    left: 8px;
  }

  .sl-shell {
    display: grid;
    grid-template-columns: 13.125rem 1fr;
    min-height: 100vh;
  }

  .sl-rail {
    background: var(--bg-grouped);
    border-inline-end: 1px solid var(--line);
    display: flex;
    flex-direction: column;
  }

  .sl-brand {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 20px 16px 8px;
    color: var(--label);
    font-size: 1rem;
    overflow-wrap: normal;
    word-break: normal;
  }

  .sl-main {
    padding: 30px 36px;
    max-width: 912px;
    width: 100%;
    min-width: 0;
  }

  .sl-topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 14px;
    margin-bottom: 16px;
  }

  .sl-topbar-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .sl-mobile-menu {
    display: none;
  }

  .sl-page-title {
    margin: 0 0 16px;
    font: 600 var(--text-title, 1.5rem) / 1.25 var(--font-ui, "Segoe UI Variable", "Segoe UI", sans-serif);
    color: var(--label);
  }

  .sl-content {
    min-width: 0;
  }

  .sl-footer {
    margin-top: 24px;
  }

  /* Adapt to text scale as well as available inline width (60em = 900px at 100%, 1800px at 200%) */
  @container (max-width: 59.9375em) {
    .sl-shell {
      grid-template-columns: 10.875rem 1fr;
    }
    .sl-main {
      padding: 20px 22px;
    }
  }

  /* Compact navigation below 48em (720px at 100%, 1440px at 200%) so rail labels never split mid-word */
  @container (max-width: 47.9375em) {
    .sl-shell {
      display: block;
    }
    .sl-rail {
      display: none;
    }
    .sl-mobile-menu {
      display: block;
    }
    .sl-main {
      padding: 18px 16px;
    }
  }
</style>
