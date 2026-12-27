import './key-display.css'

import {
  useEffect,
  useState,
  useSyncExternalStore,
} from 'react'

import { type GlobalKey, globalStroke } from './global-key'
import { Hhkb } from './hhkb'
import {
  keyChannel,
  keyLifetime,
  type KeyMode,
  listenForClicks,
  listenForKeys,
  type MouseButton,
  type Stroke,
} from './key-input'
import { useAppSettings } from '@/hooks/use-app-settings'

import type { AssistantLayout, KeyAppearance } from '@/ipc'

// The main window and menubar each have a separate webview. Only Mini
// consumes these app-local events. Global feedback has its own opt-in channel.
export function KeySource() {
  const { data } = useAppSettings()
  const enabled = /Mac/.test(navigator.userAgent) && data?.assistantEnabled.value && (data.assistantKeyDisplay ?? 'off') !== 'off'
  const mouseClicks = data?.assistantMouseClicks
  useEffect(() => {
    if (!enabled || typeof BroadcastChannel === 'undefined') {
      return
    }
    const channel = new BroadcastChannel(keyChannel)
    const stop = listenForKeys(stroke => channel.postMessage(stroke))
    const stopClicks = mouseClicks ? listenForClicks(button => channel.postMessage(button)) : undefined
    return () => {
      stop()
      stopClicks?.()
      channel.close()
    }
  }, [enabled, mouseClicks])
  return null
}

interface Props {
  mode: Exclude<KeyMode, 'off'>
  rect: NonNullable<AssistantLayout['keys']>
  above: boolean
  globalKeys?: boolean
  mouseClicks?: boolean
  appearance?: KeyAppearance
}

function append(last: Stroke | null, next: Stroke): Stroke {
  if (last?.text && next.labels.length === 1 && next.labels[0] === '⇧') {
    return { ...last, codes: next.codes }
  }
  if (last?.text && next.labels.length === 1 && next.labels[0] === '⌫') {
    const text = [...last.text].slice(0, -1)
    return { ...next, text: text.join('') || undefined, labels: [...last.labels.slice(-4), '⌫'] }
  }
  if (!next.text || !last?.text) {
    return next
  }
  return {
    labels: [...last.labels, ...next.labels].slice(-5),
    text: [...(last.text + next.text)].slice(-32).join(''),
    codes: next.codes,
  }
}

const slots = ['first', 'second', 'third', 'fourth', 'fifth']

const darkQuery = '(prefers-color-scheme: dark)'

function subscribeAppearance(notify: () => void) {
  const media = globalThis.matchMedia?.(darkQuery)
  media?.addEventListener('change', notify)
  return () => media?.removeEventListener('change', notify)
}

function systemAppearance() {
  return globalThis.matchMedia?.(darkQuery).matches ? 'dark' : 'light'
}

function listenGlobal(onKey: (key: GlobalKey) => void, onClick?: (button: MouseButton) => void) {
  let disposed = false
  const listeners: (() => void)[] = []
  void import('@/lib/tauri-event-bridge').then(({ subscribe }) => {
    if (disposed) {
      return
    }
    function register(off: () => void) {
      if (disposed) {
        off()
      } else {
        listeners.push(off)
      }
    }
    const keys = subscribe<GlobalKey>('assistant:global-key', (key) => {
      if (!disposed) {
        onKey(key)
      }
    }, 'assistant').then(register)
    const clicks = onClick && subscribe<MouseButton>('assistant:global-click', (button) => {
      if (!disposed) {
        onClick(button)
      }
    }, 'assistant').then(register)
    return Promise.all([keys, clicks])
  }).catch(() => { /* App-local feedback still works outside Tauri. */ })
  return () => {
    disposed = true
    for (const off of listeners) {
      off()
    }
  }
}

function MouseIcon({ button }: { button: MouseButton }) {
  return (
    <svg className="assistant-mouse" data-mouse-button={button} viewBox="0 0 20 26" fill="none" stroke="currentColor" strokeWidth="1.5">
      <rect x="1.5" y="1.5" width="17" height="23" rx="8.5" />
      <path d="M2 12h16M10 2v10" />
      {button === 'left' && <path fill="currentColor" d="M2 11a8 9 0 0 1 8-9v9Z" />}
      {button === 'right' && <path fill="currentColor" d="M18 11a8 9 0 0 0-8-9v9Z" />}
      <rect x="7.8" y="4.5" width="4.4" height="6" rx="2.2" fill={button === 'middle' ? 'currentColor' : 'var(--keys-surface)'} />
    </svg>
  )
}

export function KeyDisplay({ mode, rect, above, globalKeys = false, mouseClicks = false, appearance = 'system' }: Props) {
  const system = useSyncExternalStore(subscribeAppearance, systemAppearance, () => 'light')
  const [click, setClick] = useState<MouseButton | null>(null)
  const [stroke, setStroke] = useState<Stroke | null>(null)
  useEffect(() => {
    let release: ReturnType<typeof setTimeout>
    let idle: ReturnType<typeof setTimeout>
    let committed: Stroke | null = null
    function show(next: Stroke | null, replace = false) {
      clearTimeout(release)
      clearTimeout(idle)
      if (!next) {
        committed = null
        setStroke(null)
        return
      }
      // Even Backspace and Space belong to the IME until it commits text.
      // Preview only the current key without editing the committed caption.
      const visible = replace || next.composing ? next : append(committed, next)
      if (!next.composing) {
        committed = replace ? null : visible
      }
      // A candidate can commit in the same frame as the selection key.
      setStroke(last => last?.composing && visible.text && visible.codes.length === 0
        ? { ...visible, codes: last.codes }
        : visible)
      release = setTimeout(() => setStroke(last => last && { ...last, codes: [] }), 180)
      idle = setTimeout(() => show(null), keyLifetime)
    }

    let clickTimer: ReturnType<typeof setTimeout>
    function showClick(button: MouseButton) {
      clearTimeout(clickTimer)
      setClick(button)
      clickTimer = setTimeout(() => setClick(null), 850)
    }
    const stopGlobal = globalKeys
      ? listenGlobal(key => show(globalStroke(key), true), mouseClicks ? showClick : undefined)
      : undefined
    const stopClicks = mouseClicks ? listenForClicks(showClick) : undefined
    const stop = listenForKeys(show)
    const channel = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel(keyChannel)
    function receive({ data }: MessageEvent<MouseButton | Stroke | null>) {
      if (typeof data === 'string') {
        if (mouseClicks) {
          showClick(data)
        }
      } else {
        show(data)
      }
    }
    channel?.addEventListener('message', receive)
    return () => {
      stopGlobal?.()
      stopClicks?.()
      clearTimeout(clickTimer)
      stop()
      channel?.removeEventListener('message', receive)
      channel?.close()
      clearTimeout(release)
      clearTimeout(idle)
    }
  }, [globalKeys, mouseClicks])

  const button = mouseClicks && click
  if (!stroke && !button) {
    return null
  }
  const caption = stroke?.text ?? stroke?.labels.join(' ')
  return (
    <div
      aria-hidden
      className="assistant-keys"
      data-appearance={appearance === 'system' ? system : appearance}
      style={{ ...rect, justifyContent: above ? 'flex-end' : 'flex-start' }}
    >
      <div
        className="assistant-keys-view"
        data-mode={mode}
        style={{ transform: `scale(${Math.min(1, rect.width / (mode === 'hhkb' ? 212 : 180))})`, transformOrigin: above ? 'bottom' : 'top' }}
      >
        <div className="assistant-keys-row">
          {stroke && (mode === 'keycaps'
            ? stroke.labels.map((key, i) => (
              <kbd key={slots[i]} data-down={stroke.codes.length > 0 && (!stroke.text || i === stroke.labels.length - 1)}>{key}</kbd>
              ))
            : <div className="assistant-keys-caption"><span>{caption === ' ' ? '␣' : caption}</span></div>)}
          {button && <MouseIcon button={button} />}
        </div>
        {mode === 'hhkb' && stroke && <Hhkb codes={stroke.codes} />}
      </div>
    </div>
  )
}
