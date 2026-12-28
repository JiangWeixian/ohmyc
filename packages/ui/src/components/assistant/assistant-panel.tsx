import { useQueryClient } from '@tanstack/react-query'
import {
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from 'react'

import { KeyDisplay } from './key-display'
import { Mini, type View } from './mini'
import { QuotaRail } from './quota-rail'
import { SessionCards } from './session-cards'
import { SignalQueue } from './signal-queue'
import {
  ASSISTANT_QUERY_KEY,
  type AssistantAgentId,
  type AssistantSession,
  useAssistant,
} from '@/hooks/use-assistant'
import { useQuota } from '@/hooks/use-quota'
import { request } from '@/lib/transport'
import { cn } from '@/lib/utils'

import type {
  AssistantLayout,
  AssistantSurface,
  KeyAppearance,
} from '@/ipc'
import type { QueueNotice } from './format'
import type { KeyMode } from './key-input'

function hasRail(surface: AssistantSurface) {
  return surface === 'hoverRail' || surface === 'rail' || surface === 'panel'
}

function turnKey({ agent, sessionId, unreadTurnId }: AssistantSession) {
  return JSON.stringify([agent, sessionId, unreadTurnId])
}

function startDrag() {
  request('assistant.start_drag', {}).catch(() => {})
}

interface AssistantPanelProps {
  keyDisplay?: KeyMode
  keyAppearance?: KeyAppearance
  mouseClicks?: boolean
  globalKeys?: boolean
}

export function AssistantPanel({ keyDisplay = 'off', keyAppearance, mouseClicks = false, globalKeys = false }: AssistantPanelProps) {
  const qc = useQueryClient()
  const { data } = useAssistant()
  const { data: quota } = useQuota()
  const [view, setView] = useState<View>('home')
  const [lastAgent, setLastAgent] = useState<AssistantAgentId | null>(null)
  const [dismissed, setDismissed] = useState(() => new Set<string>())
  const [layout, setLayout] = useState<AssistantLayout & { surface: AssistantSurface; view: View; rows: number }>({
    surface: 'mini', view: 'home', rows: 0, expanded: false, mirrored: false, miniTop: 0,
  })
  const { mirrored, miniTop, viewport } = layout
  const [notice, setNotice] = useState<QueueNotice | null>(null)
  const [nowMs, setNowMs] = useState(() => Date.now())
  const railButtonsRef = useRef(new Map<AssistantAgentId, HTMLButtonElement>())
  const jumpRef = useRef(0)
  const rootRef = useRef<HTMLDivElement>(null)
  const hoverTimerRef = useRef<ReturnType<typeof setTimeout>>(undefined)

  const agents = data?.agents ?? []
  const sessions = agents.flatMap(a => a.sessions).toSorted((a, b) => b.lastActivityAtMs - a.lastActivityAtMs)
  const unread = sessions.filter(s => s.unreadTurnId)
  const tasks = sessions.filter(s => s.status === 'working' || s.status === 'needsApproval' || s.unreadTurnId || s.concurrentWork)
  const working = tasks.some(s => s.status === 'working' || s.concurrentWork)
  const pending = agents.reduce((sum, a) => sum + a.pendingSessions, 0)
  const preferred = agents.find(a => a.agent === lastAgent) ?? agents.find(a => a.agent === unread[0]?.agent) ?? agents[0]
  const agent = view === 'panel' ? preferred : null
  const cards = view === 'tasks' ? tasks : unread
  const preview = view === 'home' && unread.some(s => !dismissed.has(turnKey(s)))
  const surface = view === 'home' ? (preview ? 'stack' : 'mini') : (view === 'tasks' || view === 'unread' ? 'list' : view)
  const rows = surface === 'list' ? Math.max(1, cards.length) : (preview ? unread.length : 0)
  const reserveKeys = keyDisplay !== 'off'
  const showRail = hasRail(surface) && hasRail(layout.surface)
  const showList = surface === 'list' && (layout.view === view || layout.rows === rows)
  const showCards = surface === layout.surface && (preview || showList)
  const queue = layout.surface === 'panel' ? agent : null

  useEffect(() => {
    const timer = setInterval(() => setNowMs(Date.now()), 30_000)
    return () => {
      clearInterval(timer)
      clearTimeout(hoverTimerRef.current)
    }
  }, [])

  useEffect(() => {
    let current = true
    request('assistant.set_layout', { surface, rows }).then((layout) => {
      if (current) {
        setLayout({ ...layout, surface, view, rows })
      }
    }).catch(() => {})
    return () => {
      current = false
    }
  }, [surface, view, rows, reserveKeys])

  function show(next: View) {
    clearTimeout(hoverTimerRef.current)
    jumpRef.current++
    setNotice(null)
    setView(next)
  }

  function select(id: AssistantAgentId) {
    setLastAgent(id)
    show(agent?.agent === id ? 'rail' : 'panel')
  }

  function dismissPreview() {
    setDismissed(new Set(unread.map(s => turnKey(s))))
  }

  function toggle(target: 'panel' | 'rail' | 'tasks' | 'unread') {
    if (view === target || (target === 'rail' && view === 'panel')) {
      dismissPreview()
      show('home')
    } else if (target === 'panel' && preferred) {
      select(preferred.agent)
    } else {
      show(target === 'panel' ? 'rail' : target)
    }
  }

  function focusTrigger() {
    const trigger = preview ? 'button[data-working]' : 'button[aria-expanded="true"]'
    rootRef.current?.querySelector<HTMLButtonElement>(trigger)?.focus()
  }

  function collapse() {
    if (agent) {
      show('rail')
      railButtonsRef.current.get(agent.agent)?.focus()
      return
    }
    if (preview || view === 'unread') {
      dismissPreview()
    }
    focusTrigger()
    show('home')
  }

  const escape = useEffectEvent((event: KeyboardEvent) => {
    if (event.key === 'Escape' && surface !== 'mini') {
      event.preventDefault()
      collapse()
    }
  })

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => escape(event)
    globalThis.addEventListener('keydown', onKey)
    return () => globalThis.removeEventListener('keydown', onKey)
  }, [])

  async function open(session: AssistantSession) {
    const attempt = ++jumpRef.current
    setNotice(null)
    try {
      const outcome = await request('assistant.open_session', {
        agent: session.agent,
        sessionId: session.sessionId,
        expectedTurnId: view === 'tasks' && session.concurrentWork ? undefined : session.unreadTurnId ?? undefined,
      })
      if (attempt !== jumpRef.current) {
        return
      }
      if (outcome.outcome === 'confirmed') {
        show('home')
      } else {
        setNotice({ session, text: outcome.reason })
      }
    } catch {
      if (attempt === jumpRef.current) {
        setNotice({ session, text: 'Could not open this session' })
      }
    } finally {
      void qc.invalidateQueries({ queryKey: ASSISTANT_QUERY_KEY })
    }
  }

  async function markViewed(session: AssistantSession) {
    if (!session.unreadTurnId) {
      return
    }
    jumpRef.current++
    setNotice(null)
    await request('assistant.mark_viewed', {
      agent: session.agent,
      sessionId: session.sessionId,
      turnId: session.unreadTurnId,
    }).catch(() => {})
    void qc.invalidateQueries({ queryKey: ASSISTANT_QUERY_KEY })
  }

  function navigateRail(event: React.KeyboardEvent) {
    if (event.defaultPrevented || (event.key !== 'ArrowDown' && event.key !== 'ArrowUp')) {
      return
    }
    const buttons = agents.map(a => railButtonsRef.current.get(a.agent))
    if (buttons.length === 0 || !(event.target instanceof HTMLButtonElement)) {
      return
    }
    const current = buttons.indexOf(event.target)
    const next = event.key === 'ArrowDown' ? current + 1 : (current === -1 ? buttons.length - 1 : current - 1)
    event.preventDefault()
    buttons[Math.max(0, Math.min(next, buttons.length - 1))]?.focus()
  }

  const actions = { nowMs, notice, onOpen: open, onMarkViewed: markViewed }

  const panel = (
    <div
      ref={rootRef}
      data-testid="assistant-panel"
      data-expanded={!!queue}
      style={viewport || layout.content
        ? {
            position: 'absolute',
            left: (viewport?.left ?? 0) + (layout.content?.left ?? 0),
            top: (viewport?.top ?? 0) + (layout.content?.top ?? 0),
            width: layout.content?.width ?? viewport?.width,
            height: layout.content?.height ?? viewport?.height,
          }
        : undefined}
      className={cn(
        'flex h-[var(--assistant-height,100dvh)] w-full select-none items-center gap-2.5 overflow-hidden text-[var(--text-primary)]',
        mirrored && 'flex-row-reverse',
      )}
      onKeyDown={showRail ? navigateRail : undefined}
      onMouseEnter={() => clearTimeout(hoverTimerRef.current)}
      onMouseLeave={() => {
        clearTimeout(hoverTimerRef.current)
        if (view === 'hoverRail') {
          hoverTimerRef.current = setTimeout(() => {
            if (![...railButtonsRef.current.values()].some(button => button.matches(':focus'))) {
              show('home')
            }
          }, 170)
        }
      }}
    >
      <Mini
        view={view}
        top={miniTop}
        working={working}
        tasks={tasks.length}
        unread={unread.length}
        pending={pending}
        onToggle={toggle}
        onDragStart={startDrag}
        onHover={(over) => {
          clearTimeout(hoverTimerRef.current)
          if (over && view === 'home') {
            hoverTimerRef.current = setTimeout(() => show('hoverRail'), 350)
          }
        }}
      />
      {showRail && (
        <div
          className={cn(
            'flex h-full max-h-[400px] min-w-0 overflow-hidden rounded-xl bg-[var(--bg-panel)] ring-1 ring-inset ring-[var(--border-standard)]',
            queue && 'flex-1',
            mirrored && 'flex-row-reverse',
          )}
        >
          <QuotaRail
            agents={agents}
            quota={quota}
            active={agent?.agent ?? null}
            onSelect={select}
            onDragStart={startDrag}
            buttonRef={(id, element) => {
              if (element) {
                railButtonsRef.current.set(id, element)
              } else {
                railButtonsRef.current.delete(id)
              }
            }}
          />
          {queue && (
            <div className={cn('flex min-w-0 flex-1 border-[var(--border-subtle)]', mirrored ? 'border-r' : 'border-l')}>
              <SignalQueue key={queue.agent} agent={queue} {...actions} onDragStart={startDrag} />
            </div>
          )}
        </div>
      )}
      {showCards && (
        <SessionCards
          key={view}
          sessions={cards}
          agents={agents}
          taskQueue={view === 'tasks'}
          preview={preview}
          onExpand={() => show('unread')}
          onEmptyFocus={focusTrigger}
          {...actions}
        />
      )}
    </div>
  )

  return (
    <>
      {panel}
      {keyDisplay !== 'off' && layout.keys && (
        <KeyDisplay
          key={`${keyDisplay}-${globalKeys}-${mouseClicks}`}
          mouseClicks={mouseClicks}
          globalKeys={globalKeys}
          mode={keyDisplay}
          appearance={keyAppearance}
          rect={{
            ...layout.keys,
            left: (viewport?.left ?? 0) + layout.keys.left,
            top: (viewport?.top ?? 0) + layout.keys.top,
          }}
          above={layout.keys.top < (layout.content?.top ?? 0) + miniTop}
        />
      )}
    </>
  )
}
