import './mini.css'

import {
  AudioLines,
  Bell,
  PanelLeft,
} from 'lucide-react'
import { useRef } from 'react'

import computer from './ohmyc-mini.png'

export type View = 'home' | 'hoverRail' | 'panel' | 'rail' | 'unread' | 'working'

interface MiniProps {
  view: View
  top: number
  working: number
  unread: number
  pending: number
  onToggle: (view: 'panel' | 'rail' | 'unread' | 'working') => void
  onHover: (over: boolean) => void
  onDragStart: () => void
}

export function Mini({ view, top, working, unread, pending, onToggle, onHover, onDragStart }: MiniProps) {
  const pressRef = useRef<MouseEvent | null>(null)
  const canOpenRef = useRef(false)
  const quotaCloseRef = useRef<{ x: number; y: number } | null>(null)
  const panelOpen = view === 'panel'
  const railOpen = view === 'rail' || view === 'panel' || view === 'hoverRail'
  const quotas = pending ? `Agent quotas, ${pending} waiting on approval` : 'Agent quotas'

  function moved(event: React.MouseEvent) {
    const start = pressRef.current
    return start && (event.screenX !== start.screenX || event.screenY !== start.screenY
      || event.clientX !== start.clientX || event.clientY !== start.clientY)
  }

  function quotaHover(event: React.MouseEvent, over: boolean) {
    const close = quotaCloseRef.current
    if (!over && close && (event.screenX !== close.x || event.screenY !== close.y)) {
      quotaCloseRef.current = null
    }
    onHover(over && !quotaCloseRef.current && event.buttons === 0)
  }

  return (
    <div className="flex h-[100px] w-[120px] shrink-0 flex-col items-center gap-0.5 self-start pt-[3px]" style={{ marginTop: top }}>
      <button
        type="button"
        title={panelOpen ? 'Click to close OhMyC panel · Drag to move' : 'Double-click to open OhMyC panel · Drag to move'}
        aria-label="OhMyC panel"
        aria-expanded={panelOpen}
        data-working={working > 0}
        className="assistant-computer relative grid size-14 cursor-grab touch-none place-items-center rounded-xl active:cursor-grabbing"
        onMouseDown={(event) => {
          pressRef.current = null
          if (event.button !== 0) {
            return
          }
          if (event.detail !== 2) {
            canOpenRef.current = !panelOpen
            event.preventDefault()
            onDragStart()
          }
          if (panelOpen || (event.detail === 2 && canOpenRef.current)) {
            pressRef.current = event.nativeEvent
          }
        }}
        onMouseMove={(event) => {
          if (moved(event)) {
            pressRef.current = null
          }
        }}
        onMouseUp={(event) => {
          if (event.button === 0 && pressRef.current && !moved(event)) {
            onToggle('panel')
          }
          pressRef.current = null
        }}
        onClick={(event) => {
          if (event.detail === 0) {
            onToggle('panel')
          }
        }}
      >
        <img className="size-12" src={computer} alt="" draggable={false} />
      </button>
      <nav aria-label="OhMyC" className="assistant-controls">
        <button
          type="button"
          aria-label={quotas}
          title={quotas}
          aria-expanded={railOpen}
          onMouseEnter={event => quotaHover(event, true)}
          onMouseDown={() => onHover(false)}
          onMouseLeave={event => quotaHover(event, false)}
          onClick={(event) => {
            quotaCloseRef.current = event.detail > 0 && (view === 'rail' || panelOpen)
              ? { x: event.screenX, y: event.screenY }
              : null
            onToggle('rail')
          }}
        >
          <PanelLeft aria-hidden size={17} strokeWidth={1.8} />
          {pending > 0 && <span aria-hidden className="absolute right-0 top-0 size-2 rotate-45 bg-[var(--accent-signal)] ring-2 ring-[var(--bg-panel)]" />}
        </button>
        <button type="button" aria-label={`Working sessions, ${working}`} title="Working sessions" aria-expanded={view === 'working'} onClick={() => onToggle('working')}>
          <AudioLines aria-hidden size={17} />
        </button>
        <button type="button" aria-label={`Unread replies, ${unread}`} title="Unread replies" aria-expanded={view === 'unread'} onClick={() => onToggle('unread')}>
          <Bell aria-hidden size={17} strokeWidth={1.8} />
          {unread > 0 && (
            <span aria-hidden className="absolute -top-1.5 right-[-5px] h-4 min-w-4 rounded-full bg-[var(--text-primary)] px-1 text-[11px] font-[590] tabular-nums leading-4 text-[var(--bg-panel)] ring-[1.5px] ring-[var(--bg-panel)]">
              {unread > 99 ? '99+' : unread}
            </span>
          )}
        </button>
      </nav>
    </div>
  )
}
