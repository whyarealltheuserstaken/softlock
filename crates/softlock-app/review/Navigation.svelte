<script lang="ts" generics="T extends string">
  let {items,current,go}:{items:readonly T[],current:T,go:(value:T)=>void}=$props()
</script>
<nav aria-label="Destinations">
  {#each items as item}
    <button aria-current={item===current?'page':undefined} onclick={()=>go(item)}>{item}</button>
  {/each}
</nav>
