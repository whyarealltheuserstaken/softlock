import { mount } from 'svelte'
import '../src/ui/tokens.css'
import './tokens.css'
import Kit from './Kit.svelte'
import Workspace from './Workspace.svelte'
import ProductionPreview from './ProductionPreview.svelte'
import { stories } from './stories'

const target = document.getElementById('root')!
if (location.search === '?kit') mount(Kit, { target })
else if (location.search === '?ui') mount(ProductionPreview, { target })
else mount(Workspace, { target, props: { stories } })

const system = matchMedia('(prefers-color-scheme: dark)')
function followSystem() {
  if (!document.documentElement.dataset.override)
    document.documentElement.dataset.theme = system.matches ? 'dark' : 'light'
}
followSystem()
system.addEventListener('change', followSystem)
