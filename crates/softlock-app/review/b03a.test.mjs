import assert from 'node:assert/strict'
import { mkdirSync, readdirSync, readFileSync, statSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { chromium } from '@playwright/test'
import { createServer } from 'vite'
import { AxeBuilder } from '@axe-core/playwright'
import product from '../src/strings/product-name.json' with { type: 'json' }

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const appDir = path.resolve(__dirname, '..')
const srcDir = path.join(appDir, 'src')
const uiDir = path.join(srcDir, 'ui')

function walkFiles(dir) {
  const results = []
  for (const entry of readdirSync(dir)) {
    const full = path.join(dir, entry)
    if (statSync(full).isDirectory()) results.push(...walkFiles(full))
    else results.push(full)
  }
  return results
}

// 1. Prove zero production imports from review/
for (const file of walkFiles(srcDir)) {
  const content = readFileSync(file, 'utf8')
  assert(
    !/from\s+['"][^'"]*review(?:\/|['"])/.test(content) && !/import\s+['"][^'"]*review(?:\/|['"])/.test(content),
    `Production file imports from review/: ${path.relative(appDir, file)}`,
  )
}

// 2. Prove zero sample/simulation claims or hardcoded preview dates/times in src/ui/
const forbiddenClaims = [
  'Simulation only',
  'Connected in scenario',
  'Sample text only',
  'No service in this simulation',
  'No update feed in this simulation',
  'Simulation saved',
  'Component simulation',
  'No sample apps found',
  './stories',
  '14:08',
  '2:08 PM',
  'Friday',
]
for (const file of walkFiles(uiDir)) {
  const content = readFileSync(file, 'utf8')
  for (const needle of forbiddenClaims) {
    assert(
      !content.includes(needle),
      `Production UI file contains forbidden sample/simulation claim "${needle}": ${path.relative(appDir, file)}`,
    )
  }
}
console.log('Boundary checks passed: 0 review/ imports in src/, 0 sample claims in src/ui/')

// 3. Verify WCAG contrast on src/ui/tokens.css (light & dark)
const css = readFileSync(path.join(uiDir, 'tokens.css'), 'utf8')
const lum = (hex) =>
  hex
    .match(/../g)
    .map((x) => parseInt(x, 16) / 255)
    .reduce((s, x, i) => s + [0.2126, 0.7152, 0.0722][i] * (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4), 0)
let paletteBlocks = 0
for (const block of css.matchAll(/\/\* palette \*\/([\s\S]+?)}/g)) {
  paletteBlocks += 1
  const p = Object.fromEntries(Array.from(block[1].matchAll(/--([\w-]+):\s*#([0-9a-fA-F]{6})/g), (m) => [m[1], lum(m[2])]))
  const ratio = (a, b) => (Math.max(p[a], p[b]) + 0.05) / (Math.min(p[a], p[b]) + 0.05)
  for (const bg of ['bg-cell', 'bg-grouped', 'selected']) {
    for (const fg of ['label', 'label-2', 'accent', 'good', 'warn', 'bad', 'edge']) {
      const r = ratio(fg, bg)
      assert(r >= (fg === 'edge' ? 3 : 4.5), `${fg} on ${bg} measured ${r.toFixed(2)}:1`)
    }
  }
  const primaryRatio = ratio('on', 'accent')
  assert(primaryRatio >= 4.5, `on/accent measured ${primaryRatio.toFixed(2)}:1`)
}
assert(paletteBlocks >= 2, 'Expected both light and dark palette blocks in src/ui/tokens.css')
console.log(`Contrast checks passed across ${paletteBlocks} palette blocks in src/ui/tokens.css`)

// 4. Verify live B-03A views in Playwright across themes, widths, 200% text, keyboard & axe
const captureDir = process.env.CAPTURE_DIR || ''
if (captureDir) mkdirSync(captureDir, { recursive: true })

const server = await createServer({ root: __dirname, server: { host: '127.0.0.1', port: 5187, strictPort: true } })
await server.listen()
let browser
try {
  browser = await chromium.launch({ channel: process.env.CHANNEL || 'msedge' })
  const context = await browser.newContext()
  const page = await context.newPage()
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (r) => {
    if (!r.url().startsWith(server.resolvedUrls.local[0])) errors.push(`External request: ${r.url()}`)
  })
  page.setDefaultTimeout(4000)

  const url = server.resolvedUrls.local[0] + '?ui'
  await page.goto(url)

  const audit = async (label) => {
    const res = await new AxeBuilder({ page }).analyze()
    assert.deepEqual(
      res.violations.map((v) => `${v.id}: ${v.help}`),
      [],
      `Axe violations on ${label}`,
    )
  }

  // Verify states: unknown/loading/conflict/error disable Start action
  const startLabel = `Start ${product.productName}`
  const startBtn = page.getByRole('button', { name: startLabel, exact: true })
  const stateSelect = page.getByLabel('Harness state')
  for (const s of ['unknown', 'loading', 'conflict', 'error']) {
    await stateSelect.selectOption(s)
    assert(await startBtn.isDisabled(), `${startLabel} must be disabled in state=${s}`)
  }
  await stateSelect.selectOption('ready')
  assert(await startBtn.isEnabled(), `${startLabel} must be enabled in state=ready`)

  // D-44 & D-48: Unknown state has 1 polite live region; Error state has 1 assertive live region (never both!)
  await stateSelect.selectOption('unknown')
  const unknownMainText = await page.locator('main').innerText()
  const detailMatches = unknownMainText.split('Cannot confirm protection state.').length - 1
  assert.equal(detailMatches, 1, `Expected 1 occurrence of unknown guidance, found ${detailMatches}`)
  assert.equal(
    await page.locator('[role="status"],[role="alert"],[aria-live]').count(),
    1,
    'Expected exactly 1 live region in unknown state',
  )
  if (captureDir) {
    await page.setViewportSize({ width: 800, height: 700 })
    await page.screenshot({ path: path.join(captureDir, 'unknown-light-800.png'), fullPage: true })
  }
  await stateSelect.selectOption('error')
  const errorLiveRegions = await page
    .locator('[role="status"],[role="alert"],[aria-live]')
    .evaluateAll((xs) => xs.map((x) => [x.getAttribute('role'), x.innerText.trim()]))
  assert.equal(
    errorLiveRegions.length,
    1,
    `D-48: Expected exactly 1 live region in error state, got ${JSON.stringify(errorLiveRegions)}`,
  )
  assert.equal(errorLiveRegions[0][0], 'alert', 'D-48: Error live region must be assertive alert')
  await stateSelect.selectOption('ready')
  assert.equal(
    await page.locator('[role="status"],[role="alert"],[aria-live]').count(),
    1,
    'D-48: Recovery back to ready must restore single polite status region',
  )

  // D-49: Shrinking from focused rail item transfers focus to Menu; expanding from Menu restores active rail route
  await page.setViewportSize({ width: 1050, height: 730 })
  await page.locator('aside').getByRole('button', { name: 'About', exact: true }).focus()
  await page.setViewportSize({ width: 360, height: 730 })
  await page.waitForTimeout(200)
  const shrunkFocus = await page.evaluate(() => [
    document.activeElement?.tagName,
    document.activeElement?.textContent?.trim(),
  ])
  assert.deepEqual(
    shrunkFocus,
    ['BUTTON', 'Menu'],
    `D-49: Shrinking while rail focused must transfer focus to Menu, got ${JSON.stringify(shrunkFocus)}`,
  )
  await page.setViewportSize({ width: 1050, height: 730 })
  await page.waitForTimeout(200)
  const expandedFocus = await page.evaluate(() => [
    document.activeElement?.tagName,
    document.activeElement?.getAttribute('aria-current'),
  ])
  assert.deepEqual(
    expandedFocus,
    ['BUTTON', 'page'],
    `D-49: Expanding while Menu focused must restore visible active route, got ${JSON.stringify(expandedFocus)}`,
  )

  // D-43: Compact Menu dialog keyboard Escape restores invoker; route selection transfers focus to H1 after close
  await page.setViewportSize({ width: 360, height: 800 })
  const menuBtn = page.getByRole('button', { name: 'Open navigation menu' })
  await menuBtn.focus()
  await page.keyboard.press('Enter')
  await page.locator('dialog[open]').waitFor()
  await page.keyboard.press('Escape')
  assert(await menuBtn.evaluate((el) => el === document.activeElement), 'Focus must return to Menu button after Escape')

  await menuBtn.focus()
  await page.keyboard.press('Enter')
  await page.locator('dialog[open]').waitFor()
  const aboutBtn = page.locator('dialog[open]').getByRole('button', { name: 'About', exact: true })
  await aboutBtn.focus()
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  const compactFocus = await page.evaluate(() => [
    document.activeElement?.tagName,
    document.activeElement?.textContent?.trim(),
  ])
  assert.deepEqual(compactFocus, ['H1', 'About'], `Compact navigation focus must land on H1 About, got ${JSON.stringify(compactFocus)}`)

  // D-43: Secondary action route change moves focus to destination H1
  await page.setViewportSize({ width: 1150, height: 850 })
  await page.locator('aside').getByRole('button', { name: 'Home', exact: true }).click()
  await page.getByRole('button', { name: 'Review readiness', exact: true }).click()
  const secondaryFocus = await page.evaluate(() => [
    document.activeElement?.tagName,
    document.activeElement?.textContent?.trim(),
  ])
  assert.deepEqual(secondaryFocus, ['H1', 'Readiness'], `Secondary route focus must land on H1 Readiness, got ${JSON.stringify(secondaryFocus)}`)

  // D-45: Lock screen preview uses injected localized values (12h, 24h, date-only, absent, unknown return method)
  await page.locator('aside').getByRole('button', { name: 'Lock screen', exact: true }).click()
  assert.equal(await page.getByTestId('preview-clock-date').innerText(), '4:45 PM · Wednesday')
  await page.getByLabel('24-hour').check()
  assert.equal(await page.getByTestId('preview-clock-date').innerText(), '16:45 · Wednesday')
  await page.getByLabel('Clock').uncheck()
  assert.equal(await page.getByTestId('preview-clock-date').innerText(), 'Wednesday')
  await page.getByLabel('Clock').check()
  await page.getByLabel('24-hour').uncheck()
  await page.getByLabel('Preview data').selectOption('absent')
  assert.equal(await page.getByTestId('preview-clock-date').count(), 0, 'Absent preview data must hide clock/date line')
  await page.getByLabel('Preview data').selectOption('localized')
  await stateSelect.selectOption('unknown')
  assert.equal(await page.getByTestId('preview-return-method').innerText(), 'Return method unverified')
  await stateSelect.selectOption('ready')

  // D-46: Adaptive compact navigation at 200% text scaling + forced colors across 719/720/800/899/900
  await page.emulateMedia({ colorScheme: 'light', forcedColors: 'active', reducedMotion: 'reduce' })
  await page.evaluate(() => (document.documentElement.style.fontSize = '200%'))
  for (const width of [719, 720, 800, 899, 900]) {
    await page.setViewportSize({ width, height: 700 })
    assert(await menuBtn.isVisible(), `Compact Menu must be visible at ${width}px with 200% text`)
    const overflowing = await page.evaluate(() =>
      [...document.querySelectorAll('main *, aside *')]
        .filter((x) => x.clientWidth && x.scrollWidth > x.clientWidth + 2)
        .map((x) => x.tagName),
    )
    assert.deepEqual(overflowing, [], `Unexpected element overflow at ${width}px 200% forced-colors: ${overflowing}`)
  }
  if (captureDir) {
    await page.setViewportSize({ width: 720, height: 700 })
    await page.screenshot({ path: path.join(captureDir, 'forced-720-200pct.png'), fullPage: true })
  }
  await page.evaluate(() => (document.documentElement.style.fontSize = '100%'))
  await page.emulateMedia({ colorScheme: 'light', forcedColors: 'none', reducedMotion: 'reduce' })

  // Verify grouped color & time controls alignment on Lock screen at 320, 360, 510
  await page.setViewportSize({ width: 1150, height: 850 })
  await page.locator('aside').getByRole('button', { name: 'Lock screen', exact: true }).click()
  for (const width of [320, 360, 510]) {
    await page.setViewportSize({ width, height: 800 })
    for (const [name, labels] of [
      ['Colors', ['Background', 'Text']],
      ['Time and date', ['Clock', '24-hour', 'Date']],
    ]) {
      const group = page.getByRole('group', { name, exact: true })
      assert.deepEqual(await group.locator('label').allInnerTexts(), labels)
      assert.equal(
        await group.locator('input').evaluateAll((inputs) => new Set(inputs.map((el) => Math.round(el.getBoundingClientRect().top))).size),
        1,
        `${name} controls must stay aligned on one row at ${width}px`,
      )
    }
  }

  // Verify all routes & themes (light, dark, forced-colors) + 100%/200% text scaling + captures
  for (const theme of ['light', 'dark', 'forced']) {
    await page.emulateMedia({
      colorScheme: theme === 'dark' ? 'dark' : 'light',
      forcedColors: theme === 'forced' ? 'active' : 'none',
      reducedMotion: 'reduce',
    })
    await page.evaluate((t) => {
      document.documentElement.dataset.override = 'true'
      document.documentElement.dataset.theme = t === 'dark' ? 'dark' : 'light'
    }, theme)

    for (const width of [320, 360, 800, 1150]) {
      await page.setViewportSize({ width, height: 800 })
      // Navigate to Home for overflow & capture
      if (await menuBtn.isVisible()) {
        await menuBtn.click()
        await page.locator('dialog[open]').getByRole('button', { name: 'Home', exact: true }).click()
      } else {
        await page.locator('aside').getByRole('button', { name: 'Home', exact: true }).click()
      }
      for (const size of [100, 200]) {
        await page.evaluate((x) => (document.documentElement.style.fontSize = x + '%'), size)
        assert(
          await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
          `Horizontal overflow on Home (${theme}, ${width}px, ${size}%)`,
        )
      }
      await page.evaluate(() => (document.documentElement.style.fontSize = '100%'))

      if (captureDir && theme !== 'forced') {
        await page.screenshot({ path: path.join(captureDir, `home-${theme}-${width}.png`), fullPage: true })
      }
    }

    // Axe audit on key routes at 1150px
    await page.setViewportSize({ width: 1150, height: 850 })
    for (const route of ['Home', 'Readiness', 'Lock screen', 'Unlock methods', 'Session', 'Shortcuts', 'Recovery', 'Updates', 'About']) {
      await page.locator('aside').getByRole('button', { name: route, exact: true }).click()
      assert(
        await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
        `Horizontal overflow on ${route} (${theme}, 1150px)`,
      )
      if (['Home', 'Lock screen', 'About'].includes(route)) {
        await audit(`${route}-${theme}`)
      }
      if (captureDir && theme !== 'forced' && ['Lock screen', 'About'].includes(route)) {
        const slug = route.toLowerCase().replace(/\s+/g, '-')
        await page.screenshot({ path: path.join(captureDir, `${slug}-${theme}-1150.png`), fullPage: true })
      }
    }
  }

  assert.deepEqual(errors, [], `Unexpected page/network errors: ${errors.join('; ')}`)
  console.log('B-03A production UI checks passed (all routes, states, themes, 200% text, keyboard, forced-colors, axe)')
} finally {
  await browser?.close()
  await server.close()
}
