import { createServer } from 'vite'
import { chromium } from '@playwright/test'
const s = await createServer({server:{host:'127.0.0.1',port:5194,strictPort:true}})
await s.listen()
const browser = await chromium.launch({channel:'msedge'})
try {
  const p = await browser.newPage({viewport:{width:1050,height:730}})
  await p.goto(s.resolvedUrls.local[0]+'?ui')
  for (const value of ['loading','unknown','error','conflict','ready']) {
    await p.getByLabel('Harness state').selectOption(value)
    await p.waitForTimeout(200)
    console.log(value, await p.locator('[role=status],[role=alert],[aria-live]').evaluateAll(xs=>xs.map(x=>[x.getAttribute('role'),x.getAttribute('aria-live'),x.innerText])))
  }
  const focus = () => p.evaluate(()=>document.activeElement.tagName+' '+document.activeElement.innerText.slice(0,25))
  await p.getByRole('button',{name:'About',exact:true}).focus()
  console.log('before',await focus())
  await p.setViewportSize({width:360,height:730})
  await p.waitForTimeout(250)
  console.log('after',await focus())
} finally { await browser.close(); await s.close() }
