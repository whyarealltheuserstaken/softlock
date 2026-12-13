import {journeys} from './journeys.mjs'
import { chromium } from '@playwright/test'
import { createServer } from 'vite'
import { AxeBuilder } from '@axe-core/playwright'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const css = readFileSync('tokens.css','utf8')
const lum = hex => hex.match(/../g).map(x=>parseInt(x,16)/255).reduce((s,x,i)=>s+[.2126,.7152,.0722][i]*(x<=.04045?x/12.92:((x+.055)/1.055)**2.4),0)
for (const block of css.matchAll(/\/\* palette \*\/([\s\S]+?)}/g)) {
  const p = Object.fromEntries(Array.from(block[1].matchAll(/--([\w-]+):\s*#(\w+)/g), m=>[m[1],lum(m[2])]))
  const ratio = (a,b) => (Math.max(p[a],p[b])+.05)/(Math.min(p[a],p[b])+.05)
  for (const bg of ['bg-cell','bg-grouped','selected']) {
    for (const fg of ['label','label-2','accent','good','warn','bad','edge'])
      assert(ratio(fg,bg)>=(fg==='edge'?3:4.5), fg+' on '+bg)
  }
  assert(ratio('on','accent')>=4.5)
  console.log('primary contrast',ratio('on','accent'))
}
const server = await createServer({server:{host:'127.0.0.1',port:5186,strictPort:true}})
await server.listen()
let browser
try {
  browser = await chromium.launch({channel:process.env.CHANNEL||'msedge'})
  const context = await browser.newContext()
  const page = await context.newPage()
  const errors = []
  page.on('pageerror',e=>errors.push(e.message))
  page.on('request',r=>{if (!r.url().startsWith(server.resolvedUrls.local[0])) errors.push(r.url())})
  page.setDefaultTimeout(3500)
  const button=name=>page.getByRole('button',{name,exact:true})
  const audit=async()=>assert.deepEqual((await new AxeBuilder({page}).analyze()).violations.map(v=>v.id),[])
  await page.goto(server.resolvedUrls.local[0]+'?kit')
  await button('Review changes').focus()
  await page.keyboard.press('Enter')
  await page.locator('dialog[open]').waitFor()
  await page.keyboard.press('Escape')
  assert(await button('Review changes').evaluate(el=>el===document.activeElement))
  for(const theme of ['light','dark','forced']) {
    await page.emulateMedia({colorScheme:theme==='dark'?'dark':'light',forcedColors:theme==='forced'?'active':'none',reducedMotion:'reduce'})
    for(const width of [320,510,720,900,1150]) {
      await page.setViewportSize({width,height:800})
      for(const size of [100,200]) {
        await page.evaluate(x=>document.documentElement.style.fontSize=x+'%',size)
        assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),theme+' '+width+' '+size)
      }
    }
    await audit()
  }
  await journeys(page,server.resolvedUrls.local[0],button,audit)
  assert.deepEqual(errors,[])
  console.log('Component checks passed')
} finally {
  await browser?.close()
  await server.close()
}

