// Only events dispatched to an OhMyC document. Never inspect a field's value
// or the clipboard. App-local feedback uses only a transient BroadcastChannel.
import { physicalLabel } from './global-key'

import type { ResolvedSettings } from '@/ipc'

export type KeyMode = ResolvedSettings['assistantKeyDisplay']
export const keyChannel = 'ohmyc:mini-keys'
export const keyLifetime = 1750

export interface Stroke {
  labels: string[]
  codes: string[]
  text?: string
  composing?: boolean
}

const glyphs: Record<string, string> = {
  Meta: '⌘',
  Control: '⌃',
  Shift: '⇧',
  Alt: '⌥',
  Enter: '↩',
  Backspace: '⌫',
  Delete: '⌦',
  Escape: '⎋',
  ' ': '␣',
  Tab: '⇥',
  CapsLock: '⇪',
  ArrowLeft: '←',
  ArrowRight: '→',
  ArrowUp: '↑',
  ArrowDown: '↓',
}

function glyph(key: string) {
  return glyphs[key] ?? (/^[a-z]$/.test(key) ? key.toUpperCase() : key)
}

function isPrivate(target: EventTarget | null) {
  if (!(target instanceof Element)) {
    return false
  }
  const tokens = target.closest('[autocomplete]')?.getAttribute('autocomplete')?.toLowerCase().split(/\s+/)
  return !!target.closest('input[type]:not([type="text"], [type="search"], [type=""]), [autocomplete*="password" i], [data-private]')
    || !!tokens?.some(token => token === 'one-time-code' || token.startsWith('cc-'))
}

const buttons = ['left', 'middle', 'right'] as const
export type MouseButton = typeof buttons[number]

export function listenForClicks(send: (button: MouseButton) => void) {
  function click(event: MouseEvent) {
    const button = buttons[event.button]
    if (button && !isPrivate(event.target)) {
      send(button)
    }
  }
  globalThis.addEventListener('mousedown', click, true)
  return () => globalThis.removeEventListener('mousedown', click, true)
}

// Listen only while the user has enabled feedback. Returning null clears
// the display across window and field changes.
export function listenForKeys(send: (stroke: Stroke | null) => void) {
  let physical: string[] = []
  let composition = false
  let committed = ''
  const clear = () => {
    committed = ''
    physical = []
    composition = false
    send(null)
  }

  function typed(text: string) {
    const chars = [...text].slice(-32)
    send({ labels: chars.slice(-5).map(char => glyph(char)), codes: physical, text: chars.join('') })
    physical = []
  }

  function preview(code: string) {
    const label = physicalLabel(code)
    if (label) {
      send({ labels: [label], codes: [code], composing: true })
    }
  }

  function keydown(event: KeyboardEvent) {
    committed = ''
    physical = []
    if (isPrivate(event.target)) {
      return
    }
    if (event.isComposing || composition || event.key === 'Process' || event.keyCode === 229) {
      preview(event.code)
      return
    }
    if (event.key === 'Dead' || event.key === 'Unidentified') {
      return
    }
    const labels: string[] = []
    for (const key of ['Control', 'Alt', 'Shift', 'Meta']) {
      if (event.getModifierState(key) || event.key === key) {
        labels.push(glyph(key))
        physical.push(event.key === key ? event.code : `${key}Left`)
      }
    }
    const modifier = ['Shift', 'Control', 'Alt', 'Meta'].includes(event.key)
    if (!modifier) {
      physical.push(event.code)
    }
    const editable = event.target instanceof HTMLElement
      && (event.target.matches('input, textarea') || event.target.isContentEditable)
    if (!event.ctrlKey && !event.metaKey && event.key.length === 1) {
      if (!editable) {
        typed(event.key)
      }
      return // use the committed input, including Option characters
    }
    if (!modifier) {
      labels.push(glyph(event.key))
    }
    send({ labels, codes: physical })
    physical = []
  }

  function input(event: Event) {
    if (!(event instanceof InputEvent) || isPrivate(event.target) || event.isComposing || composition) {
      return
    }
    // Some input methods send a final insertText after compositionend.
    if (event.inputType === 'insertText' && event.data && event.data !== committed) {
      typed(event.data)
    }
    committed = ''
  }

  function start(event: CompositionEvent) {
    composition = true
    // WebKit may dispatch an ordinary editable keydown before compositionstart.
    const pending = physical.at(-1)
    if (pending && !isPrivate(event.target)) {
      preview(pending)
    }
    physical = []
  }
  function end(event: CompositionEvent) {
    composition = false
    if (event.data && !isPrivate(event.target)) {
      committed = event.data
      typed(event.data)
      queueMicrotask(() => {
        committed = ''
      })
    }
  }

  globalThis.addEventListener('keydown', keydown, true)
  globalThis.addEventListener('input', input, true)
  globalThis.addEventListener('compositionstart', start, true)
  globalThis.addEventListener('compositionend', end, true)
  globalThis.addEventListener('blur', clear)
  globalThis.addEventListener('focusin', clear)
  return () => {
    globalThis.removeEventListener('keydown', keydown, true)
    globalThis.removeEventListener('input', input, true)
    globalThis.removeEventListener('compositionstart', start, true)
    globalThis.removeEventListener('compositionend', end, true)
    globalThis.removeEventListener('blur', clear)
    globalThis.removeEventListener('focusin', clear)
  }
}
