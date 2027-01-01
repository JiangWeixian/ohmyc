// Loaded only by native.py in the actual desktop WKWebViews.
const { metadata, invoke } = globalThis.__TAURI_INTERNALS__
const label = metadata.currentWindow.label
const $ = selector => document.querySelector(selector)
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))

async function report(step, result = {}) {
  const response = await fetch('/__proof', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ label, step, ...result }),
  })
  if (!response.ok) {
    throw new Error('Evidence receiver unavailable')
  }
  return response.json()
}

async function until(description, check) {
  const end = Date.now() + 20_000
  do {
    const value = await check()
    if (value) {
      return value
    }
    await delay(100)
  } while (Date.now() < end)
  throw new Error(`Timeout waiting for ${description}`)
}

const find = selector => until(selector, () => $(selector))
async function hasReached(step) {
  const steps = await report('poll')
  return steps.includes(step)
}
const reached = step => until(step, () => hasReached(step))
const queueOnly = $('script[data-sync]').dataset.mode === 'queue'
const switchSelector = '[aria-label="Show the assistant panel"]'

async function toggle(enabled, step) {
  const control = await find(`${switchSelector}:not(:disabled)`)
  if (control.getAttribute('aria-checked') !== String(!enabled)) {
    throw new Error('Wrong initial switch state')
  }
  await report(`click-${step}`)
  control.click()
  await find(`${switchSelector}[aria-checked="${enabled}"]:not(:disabled)`)
  await report(step, { enabled })
}

async function main() {
  await find('nav[aria-label="Primary"]')
  const status = await invoke('timeline_status')
  await report('timeline', { sessions: status.session_count, sync: status.last_sync_at })
  await reached('checked')
  const settings = await find('a[href="/explore/settings"]')
  settings.click()
  await find(switchSelector)
  await toggle(true, 'enabled')
  if (queueOnly) {
    return
  }
  await reached('first-panel')
  const keycaps = await until('Keycaps', () => [...document.querySelectorAll('[aria-label="Key display"] button')]
    .find(button => button.textContent === 'Keycaps' && !button.disabled))
  keycaps.click()
  await until('Keycaps selected', () => keycaps.getAttribute('aria-pressed') === 'true')
  const appearance = '[aria-label="Input appearance"]'
  await until('System key appearance', () => $(`${appearance} [aria-pressed="true"]`)?.textContent === 'System')
  const dark = await until('Dark key appearance', () => [...document.querySelectorAll(`${appearance} button`)]
    .find(button => button.textContent === 'Dark' && !button.disabled))
  dark.click()
  await until('Dark selected', () => dark.getAttribute('aria-pressed') === 'true')
  const mouse = await find('[aria-label="Mouse clicks"][aria-checked="false"]:not(:disabled)')
  mouse.click()
  await until('Mouse clicks enabled', () => mouse.getAttribute('aria-checked') === 'true')
  await find('[aria-label="Global key display"][aria-checked="false"]')
  const input = await find('input[aria-label="Try key display"]')
  input.focus()
  await report('keycaps')
  await reached('input-ready')
  input.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 2 }))
  await reached('click-shown')
  // Reproduce the WebKit IME commit sequence without changing the OS input source.
  input.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }))
  input.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: 'Process', code: 'KeyN', isComposing: true }))
  await reached('physical-preview')
  input.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true, data: '你好' }))
  input.dispatchEvent(new InputEvent('input', { bubbles: true, data: '你好', inputType: 'insertText' }))
  await report('composition-sent')
  await reached('thread-updated')
  await toggle(false, 'disabled')
  await reached('closed')
  await toggle(true, 'reopened')
  await reached('second-panel')
  await toggle(false, 'final-off')
  await reached('closed-again')
  await find(`${switchSelector}[aria-checked="false"]`)
  const finalStatus = await invoke('timeline_status')
  await report('responsive', { sessions: finalStatus.session_count })
}

async function assistant() {
  const panel = await find('[data-testid="assistant-panel"]')
  const reopened = await hasReached('closed')
  await find('button[aria-label="Task queue, 1"]')
  const rail = await find('button[aria-label="Agent quotas"]')
  rail.click()
  const t3 = await find('button[aria-label="T3 Code, 1 session"]')
  t3.click()
  const thread = reopened ? 'Updated verification thread' : 'Native verification thread'
  await until('T3 thread title', () => panel.textContent.includes(thread))
  await report(reopened ? 'second-panel' : 'first-panel', { agent: t3.getAttribute('aria-label'), thread })
  if (reopened) {
    return
  }
  if (queueOnly) {
    await taskQueue(thread)
    return
  }
  await reached('keycaps')
  await until('Keycaps settings', async () => {
    const settings = await invoke('settings_get')
    return settings.assistantKeyDisplay === 'keycaps' && settings.assistantKeyAppearance === 'dark' && settings.assistantMouseClicks
  })
  const preview = new Promise((resolve) => {
    const observer = new MutationObserver(() => {
      if ($('[data-mode="keycaps"] kbd[data-down="true"]')?.textContent === 'N') {
        observer.disconnect()
        resolve()
      }
    })
    observer.observe(document.body, { childList: true, subtree: true, attributes: true })
  })
  await report('input-ready')
  const click = await find('[data-appearance="dark"] [data-mouse-button="right"]')
  if (getComputedStyle(click).backgroundColor !== 'rgb(29, 30, 33)') {
    throw new Error('Dark mouse feedback did not render')
  }
  await report('click-shown')
  await preview
  await report('physical-preview')
  await until('Chinese keycaps', () => $('[data-mode="keycaps"]')?.textContent === '你好')
  const cap = await find('[data-appearance="dark"] [data-mode="keycaps"] kbd')
  if (getComputedStyle(cap).color !== 'rgb(245, 245, 246)') {
    throw new Error('Dark keycap text did not render')
  }
  await until('transient keycaps cleared', () => !$('[data-mode="keycaps"]'))
  await report('composition-shown', { matched: true, cleared: true })
  await until('live thread update', () => panel.textContent.includes('Updated verification thread'))
  await report('thread-updated')
}

async function taskQueue(thread) {
  const queue = 'section[aria-label="Task queue"]'
  const bell = 'section[aria-label="Unread replies"]'
  const waveform = await find('button[aria-label="Task queue, 1"]')
  waveform.click()
  const task = await find(`${queue} button[data-session]`)
  await until('running task', () => task.textContent.includes(thread) && task.textContent.includes('Working')
    && $('button[data-working="true"]') && $('button[aria-label="Unread replies, 0"]'))
  await report('queue-working', { thread })

  await until('completed task retained', () => task.isConnected && task.textContent.includes('Replied · Verification complete')
    && $('button[data-working="false"]') && $('button[aria-label="Unread replies, 1"]')
    && $(`${queue} button[aria-label="Mark ${thread} viewed"]`))
  await report('queue-unread', { text: task.textContent })
  $('button[aria-label="Unread replies, 1"]').click()
  const unread = await find(`${bell} button[data-session]`)
  if (unread.dataset.session !== task.dataset.session || !unread.textContent.includes('Verification complete')) {
    throw new Error('Bell and task queue disagree')
  }
  await report('bell-unread', { text: unread.textContent })
  await until('T3 visit', () => $(bell)?.textContent.includes('No unread replies.')
    && $('button[aria-label="Unread replies, 0"]') && $('button[aria-label="Task queue, 0"]'))
  $('button[aria-label="Task queue, 0"]').click()
  await until('empty queue', () => $(queue)?.textContent.includes('No tasks.'))
  await report('queue-cleared')

  // One parent row represents both outcomes. Acknowledging the newer
  // side result must expose the previous main reply on that same row.
  const single = status => until(status, () => $('button[aria-label="Task queue, 1"]')
    && $('button[aria-label="Unread replies, 1"]') && $(`${queue} button[data-session] [title="${status}"]`))
  const cleared = () => until('read receipts', () => $(queue)?.textContent.includes('No tasks.')
    && $('button[aria-label="Unread replies, 0"]') && $('button[aria-label="Task queue, 0"]'))
  const mark = `${queue} button[aria-label="Mark Receipt fixture viewed"]`
  await single('Failed')
  const parent = $(`${queue} button[data-session]`).dataset.session
  await report('side-unread', { parent })
  $(mark).click()
  const preview = '更新已完成，验证通过。'
  await single(`Replied · ${preview}`)
  if ($(`${queue} button[data-session]`).dataset.session !== parent) {
    throw new Error('Main and side results must share a row')
  }
  $('button[aria-label="Unread replies, 1"]').click()
  const reply = await find(`${bell} button[data-session]`)
  if (reply.dataset.session !== parent || !reply.textContent.includes(preview)) {
    throw new Error('The bell lost the Antigravity reply preview')
  }
  $('button[aria-label="Task queue, 1"]').click()
  await single(`Replied · ${preview}`)
  await report('main-unread', { parent, preview })
  $(mark).click()
  await cleared()
  await report('side-cleared')
  await single('Interrupted')
  await report('codex-unread')
  await cleared()
  await report('receipts-cleared')
}

async function drive() {
  // A different dev app reloading localhost must never receive clicks.
  const sync = Number($('script[data-sync]').dataset.sync)
  const own = await invoke('timeline_status')
  if (!sync || own.last_sync_at !== sync || own.session_count !== 0) {
    throw new Error('Unrelated desktop instance')
  }
  switch (label) {
    case 'popover': {
      const open = await find('button.menubar-open')
      if (!open.textContent.includes('Open OhMyC')) {
        throw new Error('Missing open command')
      }
      await report('open-main')
      open.click()

      break
    }
    case 'main': {
      await main()

      break
    }
    case 'assistant': {
      await assistant()

      break
    }
    default: {
      throw new Error('Unexpected webview')
    }
  }
}

try {
  await drive()
} catch (error) {
  await report('failure', { error: error.message })
}
