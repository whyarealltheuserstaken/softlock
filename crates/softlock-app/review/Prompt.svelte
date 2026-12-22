<script lang="ts">
  import type { Snippet } from 'svelte'
  let {title,children,onclose}:{title:string,children:Snippet,onclose?:()=>void}=$props()
  let el:HTMLDialogElement
  export function show(){el.showModal()}
  export function close(){el.close()}
</script>
<dialog {onclose} bind:this={el} aria-label={title}>
  <h2>{title}</h2>
  <button onclick={close}>Cancel</button>
  {@render children()}
</dialog>

