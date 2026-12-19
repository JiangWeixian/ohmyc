// The expanded panel: one agent's sessions, the ones needing attention
// first. Opening a row jumps back to the original session.
import { Check, CornerDownLeft } from 'lucide-react'
import {
  useEffect,
  useRef,
  useState,
} from 'react'

import {
  formatRelative,
  noticeFor,
  type QueueNotice,
} from './format'
import { StatusBadge } from './status-badge'
import { cn } from '@/lib/utils'

import type { AssistantAgent, AssistantSession } from '@/hooks/use-assistant'

export interface SessionActions {
  notice: QueueNotice | null
  nowMs: number
  onOpen: (session: AssistantSession) => void
  onMarkViewed: (session: AssistantSession) => void
}

interface SignalQueueProps extends SessionActions {
  agent: AssistantAgent
  onDragStart: () => void
}

function Key({ children }: { children: string }) {
  return (
    <kbd className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1 font-mono-theme text-[10px] leading-4 text-[var(--text-secondary)]">
      {children}
    </kbd>
  )
}

export function SignalQueue({ agent, notice, nowMs, onOpen, onMarkViewed, onDragStart }: SignalQueueProps) {
  const sessions = agent.sessions
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const listRef = useRef<HTMLDivElement>(null)
  // Selection follows the session, not the position: the list re-sorts as
  // events arrive and the highlighted row must not silently become another.
  const selectedIndex = Math.max(0, sessions.findIndex(s => s.sessionId === selectedId))
  const selected = sessions[selectedIndex]

  useEffect(() => {
    listRef.current?.focus()
  }, [agent.agent])

  useEffect(() => {
    listRef.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView?.({ block: 'nearest' })
  }, [selectedIndex])

  const move = (delta: number) => {
    const next = sessions[Math.min(sessions.length - 1, Math.max(0, selectedIndex + delta))]
    if (next) {
      setSelectedId(next.sessionId)
    }
  }

  const onKeyDown = (event: React.KeyboardEvent) => {
    const insideButton = event.target instanceof HTMLElement && event.target.closest('button') !== null
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      move(1)
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      move(-1)
    } else if (insideButton) {
      // The row's own button handles Enter and other keys itself.
    } else if (event.key === 'Enter' && selected) {
      event.preventDefault()
      onOpen(selected)
    } else if ((event.key === 'm' || event.key === 'M') && selected?.unreadTurnId) {
      event.preventDefault()
      onMarkViewed(selected)
    }
  }

  return (
    <section aria-label={`${agent.displayName} sessions`} className="flex min-w-0 flex-1 flex-col">
      <header
        data-testid="assistant-queue-drag"
        onMouseDown={onDragStart}
        className="flex h-9 shrink-0 cursor-grab items-center justify-between px-3"
      >
        <h2 className="text-[13px] font-[510] text-[var(--text-primary)]">
          <span className="text-[var(--text-tertiary)]">OhMyC</span>
          {' '}
          {agent.displayName}
        </h2>
        <span className="text-[11px] tabular-nums text-[var(--text-tertiary)]">
          {sessions.length}
          {' '}
          {sessions.length === 1 ? 'session' : 'sessions'}
        </span>
      </header>
      {sessions.length === 0
        ? (
            <p className="flex flex-1 items-center justify-center px-6 text-center text-[12px] text-[var(--text-tertiary)]">
              No open sessions.
            </p>
          )
        : (
            <div
              ref={listRef}
              role="listbox"
              tabIndex={0}
              aria-label={`${agent.displayName} sessions, attention first`}
              aria-activedescendant={selected ? `assistant-row-${selected.sessionId}` : undefined}
              onKeyDown={onKeyDown}
              className="min-h-0 flex-1 overflow-y-auto outline-none"
            >
              {sessions.map((session, index) => {
                const isSelected = index === selectedIndex
                const hint = noticeFor(notice, session)
                return (
                  <div
                    key={session.sessionId}
                    id={`assistant-row-${session.sessionId}`}
                    role="option"
                    aria-selected={isSelected}
                    onClick={() => {
                      setSelectedId(session.sessionId)
                      onOpen(session)
                    }}
                    onMouseMove={() => setSelectedId(session.sessionId)}
                    className={cn(
                      'group flex h-[46px] cursor-pointer items-center gap-3 px-3 transition-[background-color] duration-100',
                      isSelected && 'bg-[var(--bg-hover)]',
                    )}
                  >
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[13px] font-[510] text-[var(--text-primary)]">
                        {session.title || 'Untitled session'}
                      </div>
                      <div
                        className={cn(
                          'truncate text-[11px]',
                          hint ? 'text-[var(--text-secondary)]' : 'text-[var(--text-tertiary)]',
                        )}
                      >
                        {hint ?? session.replyPreview ?? `${agent.displayName} / ${session.project || '—'}`}
                      </div>
                    </div>
                    {session.unreadTurnId && (
                      <button
                        type="button"
                        aria-label={`Mark ${session.title || 'session'} viewed`}
                        title="Mark viewed (m)"
                        onFocus={() => setSelectedId(session.sessionId)}
                        onClick={(event) => {
                          event.stopPropagation()
                          onMarkViewed(session)
                        }}
                        className={cn(
                          'flex size-6 shrink-0 items-center justify-center rounded text-[var(--text-tertiary)] transition-[opacity,background-color] duration-100',
                          'hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)] focus-visible:opacity-100',
                          isSelected || hint ? 'opacity-100' : 'opacity-0 group-hover:opacity-100',
                        )}
                      >
                        <Check size={13} />
                      </button>
                    )}
                    <StatusBadge status={session.status} />
                    <span className="w-6 shrink-0 text-right font-mono-theme text-[10px] tabular-nums text-[var(--text-quaternary)]">
                      {formatRelative(session.lastActivityAtMs, nowMs)}
                    </span>
                    <CornerDownLeft
                      aria-hidden="true"
                      size={12}
                      className={cn(
                        'shrink-0',
                        session.canJump ? 'text-[var(--text-tertiary)]' : 'text-[var(--text-quaternary)] opacity-40',
                      )}
                    />
                  </div>
                )
              })}
            </div>
          )}
      {/* Announces why a jump did not clear a row; the row shows the same text. */}
      <div aria-live="polite" className="sr-only">{notice?.text}</div>
      <footer className="flex h-7 shrink-0 items-center justify-between border-t border-[var(--border-subtle)] px-3 text-[10px] text-[var(--text-quaternary)]">
        <span className="flex items-center gap-1">
          <Key>↑</Key>
          <Key>↓</Key>
          Navigate
          <span className="w-1.5" />
          <Key>↵</Key>
          Open original
        </span>
        <span className="flex items-center gap-1">
          <Key>Esc</Key>
          Compact
        </span>
      </footer>
    </section>
  )
}
