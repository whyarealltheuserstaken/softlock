<script lang="ts">
  import type { Snippet } from 'svelte'
  let {children, onclick, primary=false, disabled=false, pending=false}:{
    children:Snippet, onclick:()=>void, primary?:boolean, disabled?:boolean, pending?:boolean
  }=$props()
</script>
<button type="button" class:primary={primary && !disabled && !pending}
  disabled={disabled||pending} aria-busy={pending} {onclick}>{@render children()}</button>
