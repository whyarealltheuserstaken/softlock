<script lang="ts">
  let {
    label,
    value = $bindable(""),
    disabled = false,
    id,
    placeholder = "",
    maxlength = 200,
    ariaDescribedBy,
    invalid = false,
    type = "text",
  }: {
    label: string;
    value: string;
    disabled?: boolean;
    id?: string;
    placeholder?: string;
    maxlength?: number;
    ariaDescribedBy?: string;
    invalid?: boolean;
    type?: "text" | "password";
  } = $props();
</script>

<input
  {id}
  {type}
  class="sl-field"
  aria-label={label}
  aria-describedby={ariaDescribedBy}
  aria-invalid={invalid ? "true" : undefined}
  {placeholder}
  {maxlength}
  bind:value
  {disabled}
/>

<style>
  .sl-field {
    max-width: 100%;
    width: 100%;
    color: var(--label);
    background: var(--bg-cell);
    padding: 6px 12px;
    border: 1px solid var(--edge);
    border-radius: var(--radius-control, 5px);
    min-height: 36px;
    font: 400 var(--text-body, 0.9375rem) / 1.4 var(--font-ui, "Segoe UI Variable", "Segoe UI", sans-serif);
  }

  .sl-field::placeholder {
    color: var(--label-2);
  }

  .sl-field[aria-invalid="true"] {
    border-color: var(--bad);
  }

  .sl-field:disabled {
    cursor: default;
    background: var(--bg-grouped);
    color: var(--label-2);
    border-color: var(--line);
  }

  @media (max-width: 719px) {
    .sl-field {
      min-height: 44px;
    }
  }
</style>
