<script lang="ts">
  import Button from './Button.svelte'
  let {discard,apply,blocked=''}:{discard:()=>void,apply:()=>void,blocked?:string}=$props()
</script>
<div class="bar draft">
  <strong>Unsaved changes</strong>
  <Button onclick={discard}>Discard</Button>
  <Button primary disabled={!!blocked} onclick={apply}>Apply changes</Button>
  {#if blocked}<small>{blocked}</small>{/if}
</div>
