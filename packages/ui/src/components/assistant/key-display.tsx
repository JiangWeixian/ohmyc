import './key-display.css'

import { useEffect, useState } from 'react'

import { type GlobalKey, globalStroke } from './global-key'
import { Hhkb } from './hhkb'
import {
  keyChannel,
  keyLifetime,
  type KeyMode,
  listenForKeys,
  type Stroke,
} from './key-input'
import { useAppSettings } from '@/hooks/use-app-settings'

import type { AssistantLayout } from '@ohmyc/shared'

// The main window and menubar each have a separate webview. Only Mini
// consumes these app-local events. Global feedback has its own opt-in channel.
export function KeySource() {
  const { data } = useAppSettings()
  const enabled = /Mac/.test(navigator.userAgent) && data?.assistantEnabled.value && (data.assistantKeyDisplay ?? 'off') !== 'off'
  useEffect(() => {
    if (!enabled || typeof BroadcastChannel === 'undefined') {
      return
    }
    const channel = new BroadcastChannel(keyChannel)
    const stop = listenForKeys(stroke => channel.postMessage(stroke))
    return () => {
      stop()
      channel.close()
    }
  }, [enabled])
  return null
}

interface Props {
  mode: Exclude<KeyMode, 'off'>
  rect: NonNullable<AssistantLayout['keys']>
  above: boolean
  globalKeys?: boolean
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

export function KeyDisplay({ mode, rect, above, globalKeys = false }: Props) {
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

    let disposed = false
    let unlisten: (() => void) | undefined
    if (globalKeys) {
      void import('@/lib/tauri-event-bridge').then(async ({ subscribe }) => {
        if (disposed) {
          return
        }
        const off = await subscribe<GlobalKey>('assistant:global-key', (key) => {
          if (!disposed) {
            show(globalStroke(key), true)
          }
        }, 'assistant')
        if (disposed) {
          off()
        } else {
          unlisten = off
        }
      }).catch(() => { /* App-local feedback still works outside Tauri. */ })
    }
    const stop = listenForKeys(show)
    const channel = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel(keyChannel)
    const receive = (event: MessageEvent<Stroke | null>) => show(event.data)
    channel?.addEventListener('message', receive)
    return () => {
      disposed = true
      unlisten?.()
      stop()
      channel?.removeEventListener('message', receive)
      channel?.close()
      clearTimeout(release)
      clearTimeout(idle)
    }
  }, [globalKeys])

  if (!stroke) {
    return null
  }
  const caption = stroke.text ?? stroke.labels.join(' ')
  return (
    <div aria-hidden className="assistant-keys" style={{ ...rect, justifyContent: above ? 'flex-end' : 'flex-start' }}>
      <div
        className="assistant-keys-view"
        data-mode={mode}
        style={{ transform: `scale(${Math.min(1, rect.width / (mode === 'hhkb' ? 212 : 180))})`, transformOrigin: above ? 'bottom' : 'top' }}
      >
        {mode === 'keycaps'
          ? stroke.labels.map((key, i) => (
            <kbd key={slots[i]} data-down={stroke.codes.length > 0 && (!stroke.text || i === stroke.labels.length - 1)}>{key}</kbd>
            ))
          : (
            <>
              <div className="assistant-keys-caption"><span>{caption === ' ' ? '␣' : caption}</span></div>
              {mode === 'hhkb' && <Hhkb codes={stroke.codes} />}
            </>
            )}
      </div>
    </div>
  )
}
