import { mount } from 'svelte'
import Kit from './Kit.svelte'
import './tokens.css'
import Workspace from './Workspace.svelte'
import {stories} from './stories'
const target=document.getElementById('root')!
if(location.search==='?kit')mount(Kit,{target})
else mount(Workspace,{target,props:{stories}})
const system = matchMedia('(prefers-color-scheme: dark)')
function followSystem() {
  if (!document.documentElement.dataset.override)
    document.documentElement.dataset.theme=system.matches?'dark':'light'
}
followSystem()
system.addEventListener('change',followSystem)

