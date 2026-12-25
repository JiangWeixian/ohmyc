#!/usr/bin/env node
// Use the UI workspace's own Vite config, dependencies and IPC fixtures.
import { execFileSync } from 'node:child_process'
import {
  mkdtempSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const ui = fileURLToPath(new URL('../../../packages/ui/', import.meta.url))
process.chdir(ui)
const require = createRequire(join(ui, 'package.json'))
const { chromium, expect } = require('@playwright/test')
const { createServer } = require('vite')

const choice = process.argv[2] ?? 'all'
const journeys = { setup, agents, appearance }
if (!['doctor', 'all', ...Object.keys(journeys)].includes(choice)) {
  throw new Error('Usage: ui.mjs [doctor|setup|agents|appearance|all]')
}

const proof = mkdtempSync(join(tmpdir(), 'ohmyc-ui-proof-'))
console.log('Evidence:', proof)
const save = (name, value) => writeFileSync(join(proof, name), value)
const scratch = mkdtempSync(join(tmpdir(), 'ohmyc-vite-'))
let server
let browser
try {
  server = await createServer({
    configFile: join(ui, 'e2e/vite.config.ts'),
    logLevel: 'error',
    cacheDir: scratch,
    server: { host: '127.0.0.1', port: 0, strictPort: false, hmr: false, open: false },
  })
  await server.listen()
  const { address, port } = server.httpServer.address()
  if (address !== '127.0.0.1') {
    throw new Error('Expected a private loopback listener')
  }
  const baseURL = `http://127.0.0.1:${port}`
  browser = await chromium.launch()
  save('run.json', JSON.stringify({
    choice,
    baseURL,
    scratch,
    pid: process.pid,
    browser: browser.version(),
    head: execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim(),
    transport: 'packages/ui/e2e/mock-handlers.ts',
  }, null, 2))

  const selected = choice === 'all' ? Object.keys(journeys) : [choice]
  for (const name of choice === 'doctor' ? ['doctor'] : ['doctor', ...selected]) {
    const context = await browser.newContext({ baseURL, serviceWorkers: 'block', reducedMotion: 'no-preference', viewport: { width: 1360, height: 880 } })
    const page = await context.newPage()
    const errors = []
    page.setDefaultTimeout(15_000)
    page.on('pageerror', error => errors.push(error.message))
    await context.route('**/*', (route) => {
      const url = new URL(route.request().url())
      if (url.origin === baseURL) {
        return route.continue()
      }
      errors.push(`Blocked unexpected request to ${url.origin}`)
      return route.abort()
    })
    await context.tracing.start({ screenshots: true, snapshots: true })
    const capture = async (step) => {
      const prefix = `${name}-${step}`
      const lines = [await page.title(), page.url()]
      if (name === 'appearance') {
        lines.push(`data-theme: ${await page.locator('html').getAttribute('data-theme')}`)
        lines.push(`ohmyc-theme: ${await page.evaluate(() => localStorage.getItem('ohmyc-theme'))}`)
      }
      lines.push(await page.locator('body').ariaSnapshot())
      save(`${prefix}.txt`, lines.join('\n'))
      await page.screenshot({ path: join(proof, `${prefix}.png`), timeout: 8000 })
    }
    try {
      await page.goto('/?scenario=ready')
      await expect(page).toHaveTitle('OhMyC E2E')
      await expect(page).toHaveURL(`${baseURL}/explore/timeline`)
      const rail = page.getByRole('navigation', { name: 'Primary' })
      await rail.waitFor()
      if (name === 'doctor') {
        await page.keyboard.press('Meta+k')
        await page.locator('[cmdk-input]').waitFor()
        await expect(page.locator('[cmdk-item]', { hasText: 'Review Agent' })).toBeVisible()
        await capture('ready')
      } else {
        await journeys[name](page, rail, capture)
      }
      expect(errors).toEqual([])
      console.log('PASS', name)
    } catch (error) {
      await capture('failure').catch(() => {})
      save(`${name}-failure.log`, [error.stack, ...errors].join('\n'))
      throw error
    } finally {
      await context.tracing.stop({ path: join(proof, `${name}.zip`) })
      await context.close()
    }
  }
} finally {
  try {
    await browser?.close()
  } finally {
    await server?.close()
    rmSync(scratch, { recursive: true, force: true })
  }
}

async function setup(page, rail, capture) {
  for (const scenario of ['missing', 'unreadable', 'error']) {
    await page.goto(`/?scenario=${scenario}`)
    await expect(page.getByRole('heading', { name: 'Monitor not connected' })).toBeVisible()
    await expect(page).toHaveURL(/\/onboard$/)
    await expect(page.getByText('Install the OhMyC plugin')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Check again' })).toBeVisible()
    await expect(rail).toHaveCount(0)
    await expect(page.getByRole('link', { name: 'Open install instructions' }))
      .toHaveAttribute('href', 'https://github.com/JiangWeixian/ohmyc-plugins')
    if (scenario === 'missing') {
      await expect(page.getByText(/could not be opened|could not confirm/)).toHaveCount(0)
    }
    if (scenario === 'unreadable') {
      await expect(page.getByText('Local monitor store exists but could not be opened.')).toBeVisible()
    }
    if (scenario === 'error') {
      await expect(page.getByText(/could not confirm the monitor connection/)).toBeVisible()
    }
    await capture(scenario)
    if (scenario === 'missing') {
      await page.evaluate(() => globalThis.__e2eSetScenario('ready'))
      await page.getByRole('button', { name: 'Check again' }).click()
      await expect(page).toHaveURL(/\/explore\/timeline$/)
      await expect(rail).toBeVisible()
      await capture('retry')
    }
  }
  await page.goto('/onboard?scenario=ready')
  await expect(page).toHaveURL(/\/explore\/timeline$/)
  await rail.waitFor()
  await capture('connected')
}

async function agents(page, rail, capture) {
  const entries = {
    rail: async () => {
      await rail.hover()
      await rail.locator('a[href="/explore/agents"]').click()
    },
    shortcut: async () => {
      await page.keyboard.press('g')
      await page.keyboard.press('a')
    },
    legacy: async () => {
      await page.keyboard.press('g')
      await page.keyboard.press('e')
    },
    palette: async () => {
      await page.keyboard.press('Meta+k')
      await page.locator('[cmdk-input]').fill('Agents')
      await page.keyboard.press('Enter')
    },
    search: async () => {
      await page.keyboard.press('Control+k')
      await page.locator('[cmdk-input]').fill('Review Agent')
      await page.locator('[cmdk-item]', { hasText: 'Review Agent' }).click()
    },
    direct: () => page.goto('/explore/agents?scenario=ready'),
  }
  for (const [entry, action] of Object.entries(entries)) {
    await page.goto('/explore/timeline?scenario=ready')
    await rail.waitFor()
    await action()
    await expect(page).toHaveURL(/\/explore\/agents(\?|$)/)
    await expect(page.getByText('Review Agent', { exact: true })).toBeVisible()
    await expect(page.getByText('Debug Agent', { exact: true })).toBeVisible()
    await capture(entry)
  }
  await page.goto('/explore/agents?scenario=empty')
  await expect(page.getByRole('heading', { name: 'No agents found' })).toBeVisible()
  await capture('empty')
}

async function appearance(page, rail, capture) {
  await page.goto('/explore/settings?scenario=ready')
  async function verifyTheme(id) {
    await expect(page.locator('html')).toHaveAttribute('data-theme', id)
    await expect.poll(() => page.evaluate(() => JSON.parse(localStorage.getItem('ohmyc-theme'))?.theme)).toBe(id)
    await page.reload()
    await expect(page.locator('html')).toHaveAttribute('data-theme', id)
    await expect(page.getByTestId(`theme-card-${id}`)).toHaveAttribute('aria-pressed', 'true')
    await capture(id)
  }
  await page.getByTestId('theme-card-amber').click()
  await verifyTheme('amber')
  for (const [key, label, id] of [
    ['Meta+k', 'Retro Wave', 'retro'],
    ['Control+k', 'Cyberpunk', 'cyberpunk'],
    ['rail', 'Phosphor Mono', 'phosphor'],
  ]) {
    if (key === 'rail') {
      await rail.hover()
      await rail.getByRole('button', { name: /^Command\b/ }).click()
    } else {
      await page.keyboard.press(key)
    }
    await page.locator('[cmdk-input]').fill(label)
    await page.locator('[cmdk-item]', { hasText: `Theme: ${label}` }).click()
    await verifyTheme(id)
  }
}
