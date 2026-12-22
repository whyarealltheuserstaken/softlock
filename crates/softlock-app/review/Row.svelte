<script lang="ts">
  import type { Snippet } from 'svelte'
  let {label,description='',children}:{label:string,description?:string,children:Snippet}=$props()
</script>
<div class="row"><div>{label}<small>{description}</small></div>{@render children()}</div>
