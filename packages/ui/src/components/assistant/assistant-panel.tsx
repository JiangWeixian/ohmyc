// The desktop assistant panel: a 56px rail of agents that expands into one
// agent's session queue. The native window resizes around it; the rail
// itself never moves on screen.
import { useQueryClient } from '@tanstack/react-query'
import {
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react'

import { QuotaRail } from './quota-rail'
import { type QueueNotice, SignalQueue } from './signal-queue'
import {
  ASSISTANT_QUERY_KEY,
  type AssistantAgentId,
  type AssistantSession,
  useAssistant,
} from '@/hooks/use-assistant'
import { useQuota } from '@/hooks/use-quota'
import { request } from '@/lib/transport'
import { cn } from '@/lib/utils'

export function AssistantPanel() {
  const qc = useQueryClient()
  const { data } = useAssistant()
  const { data: quota } = useQuota()
  const [active, setActive] = useState<AssistantAgentId | null>(null)
  const [mirrored, setMirrored] = useState(false)
  const [notice, setNotice] = useState<QueueNotice | null>(null)
  const [nowMs, setNowMs] = useState(() => Date.now())
  const railButtonsRef = useRef(new Map<AssistantAgentId, HTMLButtonElement>())

  const agents = data?.agents ?? []
  const agent = agents.find(a => a.agent === active) ?? null

  useEffect(() => {
    const timer = setInterval(() => setNowMs(Date.now()), 30_000)
    return () => clearInterval(timer)
  }, [])

  // A reloaded webview starts collapsed; make the native window agree.
  useEffect(() => {
    request('assistant.set_expanded', { expanded: false }).catch(() => {})
  }, [])

  const collapse = useCallback(async () => {
    const previous = active
    setActive(null)
    setNotice(null)
    // Shrink only after the queue is gone, so it is never clipped mid-frame.
    await request('assistant.set_expanded', { expanded: false }).catch(() => {})
    if (previous) {
      railButtonsRef.current.get(previous)?.focus()
    }
  }, [active])

  const select = useCallback(async (id: AssistantAgentId) => {
    if (id === active) {
      await collapse()
      return
    }
    setNotice(null)
    if (active === null) {
      // Grow first: the queue must not render into a 56px window.
      try {
        const layout = await request('assistant.set_expanded', { expanded: true })
        setMirrored(layout.mirrored)
      } catch {
        return
      }
    }
    setActive(id)
  }, [active, collapse])

  const open = useCallback(async (session: AssistantSession) => {
    setNotice(null)
    try {
      const outcome = await request('assistant.open_session', {
        agent: session.agent,
        sessionId: session.sessionId,
        expectedTurnId: session.unreadTurnId ?? undefined,
      })
      if (outcome.outcome === 'confirmed') {
        await collapse()
      } else {
        // Unread is untouched; say why and leave the panel open.
        setNotice({ sessionId: session.sessionId, text: outcome.reason })
      }
    } catch {
      setNotice({ sessionId: session.sessionId, text: 'Could not open this session' })
    }
    void qc.invalidateQueries({ queryKey: ASSISTANT_QUERY_KEY })
  }, [collapse, qc])

  const markViewed = useCallback(async (session: AssistantSession) => {
    if (!session.unreadTurnId) {
      return
    }
    setNotice(null)
    await request('assistant.mark_viewed', {
      agent: session.agent,
      sessionId: session.sessionId,
      turnId: session.unreadTurnId,
    }).catch(() => {})
    void qc.invalidateQueries({ queryKey: ASSISTANT_QUERY_KEY })
  }, [qc])

  const startDrag = useCallback(() => {
    request('assistant.start_drag', {}).catch(() => {})
  }, [])

  useEffect(() => {
    if (active === null) {
      return
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        void collapse()
      }
    }
    globalThis.addEventListener('keydown', onKey)
    return () => globalThis.removeEventListener('keydown', onKey)
  }, [active, collapse])

  return (
    <div
      data-testid="assistant-panel"
      data-expanded={agent ? 'true' : 'false'}
      className={cn(
        'flex h-dvh w-full select-none overflow-hidden rounded-xl border border-[var(--border-standard)] bg-[var(--bg-panel)] text-[var(--text-primary)]',
        mirrored && 'flex-row-reverse',
      )}
    >
      <QuotaRail
        agents={agents}
        quota={quota}
        active={agent ? active : null}
        onSelect={(id) => {
          void select(id)
        }}
        onDragStart={startDrag}
        buttonRef={(id, element) => {
          if (element) {
            railButtonsRef.current.set(id, element)
          } else {
            railButtonsRef.current.delete(id)
          }
        }}
      />
      {agent && (
        <div className={cn('flex min-w-0 flex-1 border-[var(--border-subtle)]', mirrored ? 'border-r' : 'border-l')}>
          <SignalQueue
            key={agent.agent}
            agent={agent}
            notice={notice}
            nowMs={nowMs}
            onOpen={(session) => {
              void open(session)
            }}
            onMarkViewed={(session) => {
              void markViewed(session)
            }}
            onDragStart={startDrag}
          />
        </div>
      )}
    </div>
  )
}
