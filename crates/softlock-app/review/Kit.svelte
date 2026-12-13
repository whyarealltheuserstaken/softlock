<script lang="ts">
  import Field from './Field.svelte'
  import Row from './Row.svelte'
  import Status from './Status.svelte'
  import Prompt from './Prompt.svelte'
  import Button from './Button.svelte'
  import Navigation from './Navigation.svelte'
  import DraftBar from './DraftBar.svelte'
  let modal:Prompt
  let current=$state('Home')
  let sample=$state('')
</script>
<main>
  <h1>Component simulation</h1>
  <Navigation items={['Home','Unlock methods']} {current} go={x=>current=x}/>
  <h2>{current}</h2>
  <div class="bar">
    <Status label="Checking…"/><Status tone="good" label="Confirmed"/>
    <Status tone="warn" label="Unknown"/><Status tone="bad" label="Unavailable"/>
  </div>
  <Row label="Message shown to anyone standing near the computer" description="Sample text only">
    <Field label="Sample message" bind:value={sample}/>
  </Row>
  <Row label="Offline" description="Wait for the service">
    <Button pending onclick={()=>{}}>Checking…</Button>
  </Row>
  <Button primary onclick={()=>modal.show()}>Review changes</Button>
  <DraftBar discard={()=>sample=''} apply={()=>modal.show()} blocked={sample?'':'Enter sample text first.'}/>
  <Prompt bind:this={modal} title="Review"><p>{sample||'Empty'}</p></Prompt>
</main>

