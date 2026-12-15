<script lang="ts">
  import product from "../../strings/product-name.json";
  import { serviceTransparency } from "../../strings/transparency";
  import Banner from "../Banner.svelte";
  import Row from "../Row.svelte";
  import Section from "../Section.svelte";
  import type { AboutViewModel } from "../types";

  let { model }: { model: AboutViewModel } = $props();
</script>

<div class="sl-about">
  <Section
    title={`${product.productName} for Windows`}
    description={serviceTransparency.intro}
  >
    <Row label="Application version">
      <span class="sl-tabular">{model.appVersion}</span>
    </Row>
    <Row label="Background service version">
      <span class="sl-tabular">{model.serviceVersion ?? "Unavailable"}</span>
    </Row>
    <Row label="License">
      <span>{model.licenseLabel}</span>
    </Row>
  </Section>

  <Banner
    tone="warn"
    title="Fail-closed protection boundary"
    message={serviceTransparency.failClosed}
  />

  {#each serviceTransparency.sections as section (section.id)}
    <Section title={section.heading} description={section.body}>
      {#if section.items.length > 0}
        <ul class="sl-about-list">
          {#each section.items as item}
            <li>{item}</li>
          {/each}
        </ul>
      {/if}
    </Section>
  {/each}
</div>

<style>
  .sl-about {
    display: grid;
    gap: 8px;
  }

  .sl-about-list {
    margin: 12px 0 4px;
    padding-inline-start: 20px;
    color: var(--label-2);
    display: grid;
    gap: 8px;
  }

  .sl-about-list li {
    line-height: 1.5;
  }
</style>
