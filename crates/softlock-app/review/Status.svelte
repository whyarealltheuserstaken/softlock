<script lang="ts">
  let {label,tone='accent'}:{label:string,tone?:'accent'|'good'|'warn'|'bad'}=$props()
</script>
<strong role="status" style:color={'var(--'+tone+')'}>{label}</strong>
