import { mount } from 'svelte'
import Kit from './Kit.svelte'
import './tokens.css'
mount(Kit,{target:document.getElementById('root')!})
const system = matchMedia('(prefers-color-scheme: dark)')
function followSystem() {
  if (!document.documentElement.dataset.override)
    document.documentElement.dataset.theme=system.matches?'dark':'light'
}
followSystem()
system.addEventListener('change',followSystem)
