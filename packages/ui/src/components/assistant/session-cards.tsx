import { Check } from 'lucide-react'
import { useLayoutEffect, useRef } from 'react'

import {
  formatRelative,
  noticeFor,
  STATUS_LABEL,
} from './format'
import {
  hasShortcutModifier,
  isMarkViewedKey,
  type SessionActions,
} from './session-actions'
import { ProviderGlyph } from '@/components/settings/provider-glyph'
import { cn } from '@/lib/utils'

import type { AssistantAgent, AssistantSession } from '@/hooks/use-assistant'

interface SessionCardsProps extends SessionActions {
  sessions: AssistantSession[]
  agents: AssistantAgent[]
  taskQueue: boolean
  preview: boolean
  onExpand: () => void
  onEmptyFocus: () => void
}

function fadeEdges(list: HTMLElement) {
  const above = list.scrollTop
  const below = list.scrollHeight - list.clientHeight - above
  const top = above > 1 ? 'transparent, black 52px' : 'black'
  const bottom = below > 1 ? 'black calc(100% - 52px), transparent' : 'black'
  list.style.maskImage = above > 1 || below > 1 ? `linear-gradient(${top}, ${bottom})` : 'none'
}

export function SessionCards({ sessions, agents, taskQueue, preview, onExpand, onEmptyFocus, notice, nowMs, onOpen, onMarkViewed }: SessionCardsProps) {
  const listRef = useRef<HTMLElement>(null)
  const focusedIndexRef = useRef<number | null>(null)
  const stacked = preview && sessions.length > 1
  const visible = preview ? sessions.slice(0, 1) : sessions

  useLayoutEffect(() => {
    if (!preview) {
      listRef.current?.querySelector('button')?.focus()
    }
  }, [preview])

  useLayoutEffect(() => {
    const index = focusedIndexRef.current
    focusedIndexRef.current = null
    if (index === null || document.activeElement !== document.body) {
      return
    }
    const rows = listRef.current!.querySelectorAll<HTMLButtonElement>('button[data-session]')
    if (rows.length > 0) {
      rows[Math.min(index, rows.length - 1)]!.focus()
    } else {
      onEmptyFocus()
    }
  })

  useLayoutEffect(() => {
    const element = listRef.current
    if (!element || preview) {
      return
    }
    fadeEdges(element)
    const observer = new ResizeObserver(() => fadeEdges(element))
    observer.observe(element)
    return () => observer.disconnect()
  }, [preview, sessions.length])

  return (
    <section
      ref={listRef}
      aria-label={taskQueue ? 'Task queue' : 'Unread replies'}
      className={cn(
        'relative isolate grid max-h-[min(400px,100%)] min-w-0 max-w-[390px] flex-1 auto-rows-[64px] gap-2',
        !preview && 'scroll-py-14 overflow-y-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden',
        stacked && (sessions.length === 2 ? 'pb-[7px]' : 'pb-[14px]'),
      )}
      onScroll={event => fadeEdges(event.currentTarget)}
    >
      {stacked && (
        <span aria-hidden className="absolute cursor-pointer inset-x-2.5 top-6 h-[47px] rounded-[14px] border border-[var(--border-standard)] bg-[var(--bg-hover)]" onClick={onExpand} />
      )}
      {stacked && sessions.length > 2 && (
        <span aria-hidden className="absolute cursor-pointer inset-x-[22px] top-[31px] -z-10 h-[47px] rounded-[14px] border border-[var(--border-standard)] bg-[var(--bg-hover)] opacity-80" onClick={onExpand} />
      )}
      {visible.length === 0 && (
        <p className="grid place-items-center rounded-[14px] border border-[var(--border-standard)] bg-[var(--bg-panel)] text-[12px] text-[var(--text-secondary)]">
          {taskQueue ? 'No tasks.' : 'No unread replies.'}
        </p>
      )}
      {visible.map((session, index) => {
        const agent = agents.find(a => a.agent === session.agent)!
        const glyph = agent.quotaProvider ?? (session.agent === 'opencode' ? 'opencodeGo' : session.agent)
        const title = session.title || 'Untitled session'
        const hint = noticeFor(notice, session)
        const status = STATUS_LABEL[session.status]
        const text = session.replyPreview?.trim()
        const reply = hint || (taskQueue && text ? `${status} · ${text}` : text || status)
        const canMark = !stacked && !!session.unreadTurnId
        return (
          <div
            key={`${session.agent}:${session.sessionId}`}
            ref={row => () => {
              // Capture focus before React removes the row from the document.
              if (!preview && row?.contains(document.activeElement)) {
                focusedIndexRef.current = index
              }
            }}
            className="group relative"
            onKeyDown={(event) => {
              if (canMark && isMarkViewedKey(event)) {
                event.preventDefault()
                onMarkViewed(session)
              } else if (!hasShortcutModifier(event) && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
                event.preventDefault()
                const rows = listRef.current?.querySelectorAll<HTMLButtonElement>('button[data-session]')
                rows?.[index + (event.key === 'ArrowDown' ? 1 : -1)]?.focus()
              }
            }}
          >
            <button
              type="button"
              data-session={session.sessionId}
              aria-expanded={stacked ? false : undefined}
              aria-label={stacked ? `Show ${sessions.length} unread replies, latest from ${agent.displayName}, ${title}` : undefined}
              onClick={() => stacked ? onExpand() : onOpen(session)}
              className="grid size-full grid-cols-[20px_minmax(0,1fr)] gap-2.5 rounded-[14px] bg-[var(--bg-panel)] px-4 pt-[13px] text-left outline-offset-[-2px] ring-1 ring-inset ring-[var(--border-standard)] hover:bg-[var(--bg-hover)] focus-visible:bg-[var(--bg-hover)] motion-safe:transition-colors motion-safe:duration-150"
            >
              <span className="relative grid size-5 place-items-center" title={agent.displayName}>
                <span className="sr-only">{agent.displayName}</span>
                {glyph === 't3code' ? <span aria-hidden className="text-[11px] font-[510]">T3</span> : <ProviderGlyph id={glyph} size={18} />}
                {taskQueue && session.unreadTurnId && (
                  <span className="absolute -bottom-px -right-0.5 size-1.5 rounded-full bg-[var(--text-primary)] ring-2 ring-[var(--bg-panel)]">
                    <span className="sr-only">Unread</span>
                  </span>
                )}
              </span>
              <span className="min-w-0">
                <span className="flex h-[17px] items-center gap-2.5">
                  <span className="truncate text-[13px] font-[510]" title={title}>{title}</span>
                  <span className="ml-auto flex max-w-[49%] shrink-0 items-center gap-1 whitespace-nowrap text-[11px] tabular-nums text-[var(--text-tertiary)]">
                    {session.project && <span className="truncate" title={session.project}>{session.project}</span>}
                    {session.project && <span aria-hidden>·</span>}
                    <time>{formatRelative(session.lastActivityAtMs, nowMs)}</time>
                  </span>
                </span>
                <span
                  title={reply}
                  aria-live={hint ? 'polite' : undefined}
                  className={cn('mt-1 block truncate text-[12.5px] leading-4 text-[var(--text-secondary)]', canMark && 'group-hover:pr-6 group-focus-within:pr-6')}
                >
                  {taskQueue && session.concurrentWork && !hint && <><span>Working</span> · </>}
                  {reply}
                </span>
              </span>
            </button>
            {canMark && (
              <button
                type="button"
                aria-label={`Mark ${title} viewed`}
                title="Mark viewed (m)"
                onClick={() => onMarkViewed(session)}
                className="absolute bottom-2 right-3 grid size-6 place-items-center rounded text-[var(--text-secondary)] opacity-0 hover:bg-[var(--bg-hover)] focus-visible:opacity-100 group-hover:opacity-100"
              >
                <Check size={14} />
              </button>
            )}
          </div>
        )
      })}
    </section>
  )
}
