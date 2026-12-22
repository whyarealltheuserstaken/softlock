<script lang="ts">
  let {label,value=$bindable(''),disabled=false}:{label:string,value:string,disabled?:boolean}=$props()
</script>
<input aria-label={label} bind:value {disabled} maxlength="200" />
