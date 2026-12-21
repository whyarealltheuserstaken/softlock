<script lang="ts">
  import product from "../src/strings/product-name.json"
  import { onDestroy, tick } from 'svelte'
  import { routes, type Route, type Story } from './stories'
  import Button from '../src/ui/Button.svelte'
  import Field from '../src/ui/Field.svelte'
  import Prompt from '../src/ui/Prompt.svelte'
  import Row from '../src/ui/Row.svelte'
  import Status from '../src/ui/Status.svelte'
  import Navigation from '../src/ui/Navigation.svelte'
  import DraftBar from '../src/ui/DraftBar.svelte'

  let {stories}:{stories: Record<Story,readonly [string,string,string]>}=$props()
  let page=$state<Route>('Home')
  let story=$state<Story>('Ready')
  let editable=$derived(['Ready','Conflict','Failure'].includes(story))
  let status=$derived(stories[story])
  let notice=$state('')
  let heading:HTMLHeadingElement
  let modal:Prompt
  let popup=$state('')
  let timer:ReturnType<typeof setTimeout>
  let step=$state(0)
  let accepted=$state(false)
  const steps=['Before you step away','Plan your return','Choose what people see','Review and rehearse']
  const defaults={mode:'Opaque',message:'',clock:true,awake:true,display:'Auto',notify:false,hotkey:'Ctrl + Alt + Shift + L',auto:true,channel:'Stable',method:'Windows Hello',date:true,hint:true,full:false,dim:50,opacity:100,bg:'#0f1726',fg:'#ffffff'}
  let saved=$state({...defaults})
  let draft=$state({...defaults})
  let dirty=$derived(JSON.stringify(saved)!==JSON.stringify(draft))
  let disabled=$derived(!editable||dirty||story==='Conflict')
  function discard(){draft={...saved};notice='Draft discarded.'}
  async function go(next:Route) {
    modal.close()
    page=next
    step=0
    notice=''
    await tick()
    heading.focus()
  }
  function open(name:string) {
    clearTimeout(timer)
    popup=name
    modal.show()
    if(name==='Preview') timer=setTimeout(()=>modal.close(),10000)
  }
  onDestroy(()=>clearTimeout(timer))
  function apply() {
    if(!editable)return
    if(story==='Conflict')return open('Compare changes')
    if(story==='Failure'){notice='Save failed. Your draft is retained.';return}
    saved={...draft}
    notice='Simulation saved.'
  }
  function start(){if(!disabled){modal.close();story='Starting';notice=''}}
  function setup(){step=1;accepted=false;notice=''}
  function theme(){
    const data=document.documentElement.dataset
    data.override='true'
    data.theme=data.theme==='dark'?'light':'dark'
  }
</script>

{#snippet navigation()}
  <Navigation items={routes} current={page} {go}/>
{/snippet}
{#snippet scene()}
  <div class="scene" style:background={draft.mode==='Opaque'?draft.bg:'hsl(214 30% '+(draft.mode==='Dimmed'?90-draft.dim*0.8:90)+'%)'}>
    <div style:color={draft.fg} style:opacity={draft.opacity/100}>
      {draft.clock?(draft.full?'14:08':'2:08 PM'):''} {draft.date?'· Friday':''}
      <div>{draft.message}</div>
    </div>
    <strong>Return with {draft.method}</strong>
  </div>
{/snippet}
{#snippet mode()}
  <Row label="Desktop visibility">
    <select aria-label="Desktop visibility" disabled={!editable} bind:value={draft.mode}>
      <option>Opaque</option><option>Dimmed</option><option>See-through</option>
    </select>
  </Row>
  {#if draft.mode!=='Opaque'}<p>People nearby may see desktop content. Preview uses a neutral sample background.</p>{/if}
{/snippet}
{#snippet methods()}
  <Row label="Preferred method">
    <select disabled={!editable} aria-label="Preferred method" bind:value={draft.method}>
      <option>Windows Hello</option><option>Windows password</option><option>{product.productName} PIN</option>
    </select>
  </Row>
  <p>Illustrative choices only. Windows enrollment and method changes require native verification.</p>
{/snippet}

<a href="#content" class="skip">Skip to content</a>
<header class="bar">
  <strong>{product.productName} · Simulation only</strong>
  <label>Scenario <select bind:value={story} onchange={()=>{notice='';step=0}}>
    {#each Object.keys(stories) as item}<option>{item}</option>{/each}
  </select></label>
  <Button onclick={theme}>Theme</Button>
  <Button onclick={()=>open('Tray')}>Tray</Button>
  <Button disabled={disabled} onclick={setup}>Setup</Button>
</header>
<div class="shell">
  <aside>{@render navigation()}</aside>
  <main id="content" tabindex="-1">
    <div class="bar top">
      <div class="mobile"><Button onclick={()=>open('Menu')}>Menu</Button></div>
      <Status label={status[0]} tone={story==='Confirmed'?'good':editable?'accent':'warn'}/>
    </div>
    <h1 bind:this={heading} tabindex="-1">{step?steps[step-1]:page}</h1>
    {#if !editable}<p>Editing and setup paused. {status[2]}</p>{/if}
    <div oninput={()=>notice=''}>
    {#if step}
      <p>Step {step} of 4</p>
      {#if step===1}
        <p>Trusted software keeps access. The service can request Windows lock on failure. This rehearsal changes nothing on your device.</p>
        <label><input type="checkbox" bind:checked={accepted}/>I understand the limits</label>
      {:else if step===2}
        {@render methods()}
      {:else if step===3}
        {@render mode()}
      {:else}
        <p>{draft.method} · {draft.mode} · Encryption unknown. No real lock test.</p>
        <Button onclick={()=>open('Preview')}>Preview for 10 seconds</Button>
      {/if}
      <div class="bar">
        <Button onclick={()=>{step=0;discard()}}>Exit setup</Button>
        {#if step>1}<Button onclick={()=>step--}>Back</Button>{/if}
        <Button primary disabled={!accepted} onclick={()=>{if(step<4)step++;else{step=0;notice='Review your draft. Protection remains off.'}}}>{step===4?'Finish rehearsal':'Next'}</Button>
      </div>
    {:else if page==='Home'}
      <h2>{status[1]}</h2>
      {#if editable}<p>{status[2]}</p>{/if}
      <div class="bar">
        <Button primary disabled={disabled} onclick={start}>Start {product.productName}</Button>
        <Button disabled={!editable} onclick={()=>open('Default OS Lock')}>Default OS Lock</Button>
        <Button onclick={()=>go(editable?'Readiness':'Recovery')}>{editable?'Review readiness':'Recovery steps'}</Button>
      </div>
      <div class="views">
        <div><h2>At the desk</h2>
          <div class="scene"><strong>{saved.mode}</strong></div>
          <p>{saved.mode==='Opaque'?'Desktop hidden during protection.':'Desktop content may remain visible.'}</p>
        </div>
        <div><h2>Compatible software</h2>
          <div class="workspace" aria-hidden="true">
            <svg viewBox="0 0 280 126" width="100%">
              <rect x="20" y="12" width="240" height="104" rx="4" fill="white"/>
              <path d="M20 30H260 M74 30V116" stroke="#b3c2dc"/>
              <path d="M33 48h28m-28 12h18m-18 12h20M88 46h88m-88 10h120" stroke="#7990ac" stroke-width="4"/>
              <path d="M88 100l32-24 32 13 32-20 24 9 32-11" fill="none" stroke="#164fa1" stroke-width="4"/>
            </svg>
          </div>
          <p>Capture and control vary by tool. Verify before leaving.</p>
        </div>
      </div>
    {:else if page==='Readiness'}
      <h2>Before starting</h2>
      <Row label="Service response"><span>{editable||story==='Confirmed'?'Connected in scenario':'Unverified'}</span></Row>
      <Row label="Return method"><span>{editable||story==='Confirmed'?saved.method+' available':'Unverified'}</span></Row>
      <Row label="Input and displays"><span>{editable?'Available to start':story==='Confirmed'?'Active in scenario':'Unverified'}</span></Row>
      <h2>During protection</h2>
      <Row label="Input restrictions and display coverage"><span>{story==='Confirmed'?'Confirmed in scenario':editable?'Checked during startup':'Unverified'}</span></Row>
      <Row label="Disk encryption and agent compatibility"><span>Untested</span></Row>
      <Button onclick={()=>go('Recovery')}>Recovery steps</Button>
    {:else if page==='Lock screen'}
      {@render scene()}
      <Button disabled={!editable} onclick={()=>open('Preview')}>Preview for 10 seconds</Button>
      {@render mode()}
      <Row label="Colors">
        <div class="bar choices" role="group" aria-label="Colors">
          <label><input type="color" disabled={!editable} bind:value={draft.bg}/>Background</label>
          <label><input type="color" disabled={!editable} bind:value={draft.fg}/>Text</label>
        </div>
      </Row>
      <Row label="Text opacity · {draft.opacity}%"><input type="range" aria-label="Text opacity" disabled={!editable} min="30" max="100" bind:value={draft.opacity}/></Row>
      {#if draft.mode==='Dimmed'}<Row label="Dimming · {draft.dim}%"><input type="range" aria-label="Dimming" disabled={!editable} min="10" max="90" bind:value={draft.dim}/></Row>{/if}
      <Row label="Time and date">
        <div class="bar choices" role="group" aria-label="Time and date">
          <label><input type="checkbox" disabled={!editable} bind:checked={draft.clock}/>Clock</label>
          <label><input type="checkbox" disabled={!editable||!draft.clock} bind:checked={draft.full}/>24-hour</label>
          <label><input type="checkbox" disabled={!editable} bind:checked={draft.date}/>Date</label>
        </div>
      </Row>
      <Row label="Instructions"><label><input type="checkbox" disabled={!editable} bind:checked={draft.hint}/>Optional hint</label></Row>
      <Row label="Public message" description="Use sample text only."><Field label="Public message" disabled={!editable} bind:value={draft.message}/></Row>
    {:else if page==='Unlock methods'}
      {@render methods()}
      <div class="bar">
        {#each ['View PIN','Set PIN'] as item}<Button disabled={!editable} onclick={()=>open('Verification')}>{item}</Button>{/each}
      </div>
    {:else if page==='Session'}
      <label><input type="checkbox" disabled={!editable} bind:checked={draft.awake}/>Keep awake</label>
      <Row label="Display power"><select aria-label="Display power" disabled={!editable} bind:value={draft.display}><option>Auto</option><option>Always</option><option>Never</option></select></Row>
      <label><input type="checkbox" disabled={!editable} bind:checked={draft.notify}/>Notify on network drop</label>
      <Row label="Battery floor, heat and network">Device readings unavailable</Row>
      <Row label="Pause background apps" description="Gentle or Strong mode">No sample apps found</Row>
      <details><summary>Windows protections</summary><p>Device restrictions, prompts, notifications, accessibility and power controls require verified operating system support.</p></details>
    {:else if page==='Shortcuts'}
      <Row label="Lock shortcut"><select aria-label="Shortcut" disabled={!editable} bind:value={draft.hotkey}><option>Ctrl + Alt + Shift + L</option><option>Ctrl + Alt + Shift + K</option></select></Row>
      <Row label="Start in tray">Local startup preference unavailable</Row>
      <Row label="Windows + L, inactivity and lid close">Native consent required</Row>
    {:else if page==='Recovery'}
      <p>Stay at this computer. If Windows locked, sign in through Windows. Wait for restoration before leaving.</p>
      <Row label="Last service response">Unavailable</Row>
      <Button onclick={()=>notice='No service in this simulation.'}>Check again</Button>
      <Button onclick={()=>open('Diagnostics')}>Review diagnostics</Button>
    {:else if page==='Updates'}
      <Row label="Channel"><select aria-label="Channel" disabled={!editable} bind:value={draft.channel}><option>Stable</option><option>Dev</option></select></Row>
      <label><input type="checkbox" disabled={!editable} bind:checked={draft.auto}/>Check automatically</label>
      <p>Last checked unavailable. Installation requires a verified native update.</p>
      <Button onclick={()=>notice='No update feed in this simulation.'}>Check for updates</Button>
    {:else}
      <h2>{product.productName} for Windows</h2>
      <p>Review based on v0.1.11 · Apache 2.0</p>
      <p>The LocalSystem service coordinates temporary settings and recovery. A signed-in desktop remains accessible to software. Use Windows lock for session isolation.</p>
    {/if}
    </div>
    {#if story==='Conflict'&&!dirty}<p>Resolve incoming changes before setup or start.</p><Button onclick={()=>open('Compare changes')}>Compare revisions</Button>{/if}
    <p role="status">{notice}</p>
    {#if dirty&&!step}<DraftBar {apply} {discard} blocked={editable?'':'Wait for verified idle.'}/>{/if}
  </main>
</div>
<Prompt bind:this={modal} title={popup} onclose={()=>{if(popup==='Verification')notice='Verification cancelled.'}}>
  {#if popup==='Menu'}{@render navigation()}
  {:else if popup==='Preview'}<p>Simulation · closes in 10 seconds</p>{@render scene()}
  {:else if popup==='Compare changes'}
    <p>Incoming display power changed from {saved.display} to Never. Your draft requests {draft.display}. Review before applying again.</p>
    <Button onclick={()=>{saved.display='Never';story='Ready';modal.close()}}>Keep draft</Button>
    <Button onclick={()=>{saved.display='Never';discard();story='Ready';modal.close()}}>Use incoming</Button>
  {:else if popup==='Tray'}
    <p>{status[0]}</p>
    <Button onclick={()=>go('Home')}>Open</Button>
    <Button disabled={disabled} onclick={start}>Start {product.productName}</Button>
    <Button disabled={!editable} onclick={()=>popup='Default OS Lock'}>Default OS Lock</Button>
    <Button onclick={()=>popup='Quit'}>Quit</Button>
  {:else if popup==='Verification'}<p>No real credentials. Cancel to return.</p>
  {:else if popup==='Diagnostics'}<p>Versions, timestamps and state codes only. No export in this simulation.</p>
  {:else if popup==='Quit'}<p>Quitting would close the tray. The service would continue.</p>
  {:else}<p>Windows sign-in would be required. No command sent.</p>{/if}
</Prompt>

<style>
  .skip{position:absolute;left:-100vw}
  .skip:focus{left:8px;background:var(--bg-cell)}
  header{padding:12px 20px;border-bottom:1px solid var(--line)}
  header strong{margin-right:auto}
  .shell{display:grid;grid-template-columns:210px 1fr;min-height:90vh}
  aside{background:var(--bg-grouped)}
  .mobile{display:none}
  .top{margin-bottom:16px;justify-content:space-between}
  .views{display:grid;grid-template-columns:1fr 1fr;gap:20px}
  .scene,.workspace{min-height:148px;display:grid;place-items:center;border-radius:6px;margin:12px 0;padding:12px;background:#101d31;color:white;text-align:center}
  .scene strong{background:#101d31;padding:8px;border-radius:5px}
  .workspace{background:#c5dcfa}
  .views .scene,.views .workspace{height:clamp(160px,13vw,200px)}
  .workspace svg{width:100%;height:100%;min-height:0}
  .views .scene{overflow:auto}
  .choices{gap:4px 16px;justify-content:flex-end}
  @media(max-width:719px){.choices{justify-content:flex-start}}
  input[type=color]{padding:2px}
  @media(max-width:899px){.shell{grid-template-columns:174px 1fr}}
  @media(max-width:719px){.mobile{display:block}aside{display:none}.shell{display:block}}
  @media(max-width:510px){.views{grid-template-columns:1fr}}
</style>


