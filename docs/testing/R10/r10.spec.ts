import {test,expect} from '@playwright/test'
import AxeBuilder from '@axe-core/playwright'
test('R10 all destinations',async({page})=>{
test.setTimeout(150000)
const problems=[]
await page.setViewportSize({width:1150,height:800})
await page.goto('/')
for(const colorScheme of ['light','dark']){
await page.emulateMedia({colorScheme})
for(const name of ['Status','Lock screen','Unlock methods','Keep awake & online','Pause apps','Hardening','Updates','About service']){
await page.locator('aside').getByRole('button',{name,exact:true}).click()
await expect(page.locator('h1')).toHaveText(name)
const result=await new AxeBuilder({page}).withTags(['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']).analyze()
for(const v of result.violations)problems.push([name,colorScheme,v.id,v.nodes.map(n=>n.target)])
await page.setViewportSize({width:320,height:760})
await page.evaluate(()=>document.documentElement.style.fontSize='200%')
await page.waitForTimeout(150)
const overflow=await page.evaluate(()=>Array.from(document.querySelectorAll('main,main *')).filter(x=>x.clientWidth>15&&x.scrollWidth>x.clientWidth+3&&getComputedStyle(x).overflowX==='visible').slice(0,6).map(x=>x.tagName+'.'+x.classList[0]))
if(overflow.length){console.log('overflow',name,overflow);if(colorScheme==='light')await page.screenshot({path:'../../captures/'+name+'-narrow.png'})}
await page.evaluate(()=>document.documentElement.style.fontSize='')
await page.setViewportSize({width:1150,height:800})
}}
console.log(JSON.stringify(problems))
expect(problems).toEqual([])
})
