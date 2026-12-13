import product from '../src/strings/product-name.json' with {type:'json'}
import assert from 'node:assert/strict'
export async function journeys(page,url,button,audit) {
  await page.goto(url)
  const pick = value=>page.getByLabel('Scenario').selectOption(value)
  const click = label=>button(label).click()
  const onPage = text=>page.getByText(text,{exact:true}).first().waitFor()
  await click('Readiness')
  await onPage('Connected in scenario')
  await onPage('Checked during startup')
  await click('Home')
  await click('Start '+product.productName)
  await pick('Unknown')
  await onPage('Protection unknown')
  assert(await button('Start '+product.productName).isDisabled())
  assert(await button('Setup').isDisabled())
  await pick('Ready')
  await click('Lock screen')
  await page.getByLabel('Public message').fill('Test note')
  await page.setViewportSize({width:320,height:750})
  await click('Preview for 10 seconds')
  await page.locator('dialog[open]').waitFor({state:'detached',timeout:12000})
  await pick('Conflict')
  assert(await button('Setup').isDisabled())
  await click('Apply changes')
  await click('Keep draft')
  await click('Apply changes')
  await onPage('Simulation saved.')
  await click('Menu')
  await click('Unlock methods')
  await click('View PIN')
  await page.keyboard.press('Escape')
  await onPage('Verification cancelled.')
  await click('Setup')
  assert(await button('Next').isDisabled())
  await page.getByRole('checkbox').first().check()
  await click('Next')
  await click('Back')
  await click('Exit setup')
  for(const width of [320,800,1150]) {
    await page.setViewportSize({width,height:850})
    for(const route of ['Home','Readiness','Lock screen','Unlock methods','Session','Shortcuts','Recovery','Updates','About']) {
      if(width<720) await click('Menu')
      await click(route)
      assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),route)
      if(width===1150 && route==='Home') await audit()
    }
  }
}


