import './key-display.css'

import { useEffect, useState } from 'react'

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
// consumes their transient events. No desktop input monitoring permission.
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

export function KeyDisplay({ mode, rect, above }: Props) {
  const [stroke, setStroke] = useState<Stroke | null>(null)
  useEffect(() => {
    let release: ReturnType<typeof setTimeout>
    let idle: ReturnType<typeof setTimeout>
    function show(next: Stroke | null) {
      clearTimeout(release)
      clearTimeout(idle)
      if (!next) {
        setStroke(null)
        return
      }
      setStroke(last => append(last, next))
      release = setTimeout(() => setStroke(last => last && { ...last, codes: [] }), 180)
      idle = setTimeout(() => setStroke(null), keyLifetime)
    }

    const stop = listenForKeys(show)
    const channel = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel(keyChannel)
    const receive = (event: MessageEvent<Stroke | null>) => show(event.data)
    channel?.addEventListener('message', receive)
    return () => {
      stop()
      channel?.removeEventListener('message', receive)
      channel?.close()
      clearTimeout(release)
      clearTimeout(idle)
    }
  }, [])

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
