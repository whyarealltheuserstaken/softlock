<script lang="ts" generics="T extends string">
  import { onMount, tick, type Snippet } from "svelte";
  import product from "../strings/product-name.json";
  import appIconUrl from "../assets/app-icon.png";
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";
  import Navigation from "./Navigation.svelte";
  import Prompt from "./Prompt.svelte";
  import Status from "./Status.svelte";
  import type { NavItemMeta, UiTone } from "./types";

  let {
    routes,
    current,
    navMeta,
    headingTitle,
    statusLabel,
    statusTone = "accent",
    statusLive = true,
    statusTestId,
    mainData,
    onNavigate,
    headerActions,
    children,
    footer,
  }: {
    routes: readonly T[];
    current: T;
    navMeta?: Partial<Record<T, NavItemMeta>>;
    headingTitle?: string;
    statusLabel: string;
    statusTone?: UiTone;
    statusLive?: boolean;
    statusTestId?: string;
    mainData?: Record<string, string | number | undefined>;
    onNavigate: (route: T) => boolean | void;
    headerActions?: Snippet;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  let shellRootEl: HTMLDivElement;
  let railEl: HTMLElement;
  let menuContainerEl: HTMLDivElement;
  let menuModal: Prompt;
  let headingEl: HTMLHeadingElement;
  let navFocusZone: "none" | "rail" | "menu" = "none";

  onMount(() => {
    const onFocusIn = (event: FocusEvent) => {
      const target = event.target;
      if (!(target instanceof Node)) {
        navFocusZone = "none";
        return;
      }
      if (railEl?.contains(target)) {
        navFocusZone = "rail";
      } else if (menuContainerEl?.contains(target)) {
        navFocusZone = "menu";
      } else {
        navFocusZone = "none";
      }
    };
    document.addEventListener("focusin", onFocusIn, true);

    const observer = new ResizeObserver(() => {
      if (!railEl || !menuContainerEl) return;
      if (document.querySelector("dialog[open]")) return;
      const railHidden = getComputedStyle(railEl).display === "none";
      const active = document.activeElement;
      const focusLostOrInRail =
        !active || active === document.body || railEl.contains(active);
      const focusLostOrInMenu =
        !active || active === document.body || menuContainerEl.contains(active);

      if (railHidden && navFocusZone === "rail" && focusLostOrInRail) {
        const menuBtn = menuContainerEl.querySelector("button");
        if (menuBtn instanceof HTMLElement) {
          navFocusZone = "menu";
          menuBtn.focus();
        }
      } else if (!railHidden && navFocusZone === "menu" && focusLostOrInMenu) {
        const activeRouteBtn =
          railEl.querySelector('button[aria-current="page"]') ??
          railEl.querySelector("button");
        if (activeRouteBtn instanceof HTMLElement) {
          navFocusZone = "rail";
          activeRouteBtn.focus();
        }
      }
    });
    if (shellRootEl) observer.observe(shellRootEl);

    return () => {
      document.removeEventListener("focusin", onFocusIn, true);
      observer.disconnect();
    };
  });

  export async function focusHeading() {
    await tick();
    navFocusZone = "none";
    headingEl?.focus();
  }

  function navigateTo(route: T) {
    const allowed = onNavigate(route);
    if (allowed === false) {
      menuModal.close({ restoreFocus: false });
      return;
    }
    menuModal.close({
      restoreFocus: false,
      onClosed: () => {
        void focusHeading();
      },
    });
  }
</script>

<div class="sl-ui sl-shell-root" bind:this={shellRootEl}>
  <a href="#sl-content" class="sl-skip">Skip to content</a>

  <div class="sl-shell-frame">
    <div class="sl-shell">
      <aside class="sl-rail" bind:this={railEl} aria-label={product.productName}>
        <div class="sl-brand">
          <img class="sl-brand-icon" src={appIconUrl} alt="" width="24" height="24" />
          <strong>{product.productName}</strong>
        </div>
        <Navigation items={routes} {current} meta={navMeta} go={navigateTo} />
      </aside>

      <main id="sl-content" class="sl-main" tabindex="-1" {...mainData}>
        <div class="sl-topbar">
          <div class="sl-mobile-menu" bind:this={menuContainerEl}>
            <Button onclick={() => menuModal.show()} ariaLabel="Open navigation menu">
              <Icon name="menu" size={16} />
              <span>Menu</span>
            </Button>
          </div>
          <span data-testid={statusTestId}>
            <Status label={statusLabel} tone={statusTone} live={statusLive} />
          </span>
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
      </main>
    </div>
  </div>

  {#if footer}
    <div class="sl-footer-dock">
      <div class="sl-footer-slot">
        {@render footer()}
      </div>
    </div>
  {/if}

  <Prompt bind:this={menuModal} title="Menu" cancelLabel="Close">
    <Navigation items={routes} {current} meta={navMeta} go={navigateTo} ariaLabel="Compact navigation" />
  </Prompt>
</div>

<style>
  .sl-shell-root {
    min-height: 100vh;
    background: var(--bg-cell);
    color: var(--label);
  }

  .sl-shell-frame {
    min-height: 100vh;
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
    grid-template-columns: 15.25rem 1fr;
    min-height: 100vh;
  }

  .sl-brand-icon {
    width: 24px;
    height: 24px;
    border-radius: 6px;
    flex: none;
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
    padding: 30px 36px 96px;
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

  .sl-footer-dock {
    position: fixed;
    inset-inline: 0;
    bottom: 0;
    z-index: 40;
    display: grid;
    grid-template-columns: 15.25rem 1fr;
    pointer-events: none;
  }

  .sl-footer-slot {
    grid-column: 2;
    max-width: 912px;
    width: 100%;
    min-width: 0;
    padding: 0 36px 20px;
    box-sizing: border-box;
  }

  /* Adapt to text scale as well as available inline width (60em = 900px at 100%, 1800px at 200%) */
  @container (max-width: 59.9375em) {
    .sl-shell {
      grid-template-columns: 10.875rem 1fr;
    }
    .sl-main {
      padding: 20px 22px 96px;
    }
  }

  @media (max-width: 59.9375em) {
    .sl-footer-dock {
      grid-template-columns: 10.875rem 1fr;
    }
    .sl-footer-slot {
      padding: 0 22px 16px;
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
      padding: 18px 16px 96px;
    }
  }

  @media (max-width: 47.9375em) {
    .sl-footer-dock {
      display: block;
    }
    .sl-footer-slot {
      grid-column: auto;
      padding: 0 16px 14px;
    }
  }
</style>
