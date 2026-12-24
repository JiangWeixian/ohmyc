// The collapsed panel: one button per agent showing quota pressure and how
// many of its sessions are waiting on approval.
import { railPercent } from './format'
import { ProviderGlyph } from '@/components/settings/provider-glyph'
import { cn } from '@/lib/utils'

import type { AssistantAgent, AssistantAgentId } from '@/hooks/use-assistant'
import type { UsageSnapshot } from '@/hooks/use-quota'

const RING_RADIUS = 14
const RING_LENGTH = 2 * Math.PI * RING_RADIUS

function QuotaRing({ percent }: { percent: number | null }) {
  const known = percent != null
  const filled = known ? Math.min(100, Math.max(0, percent)) / 100 : 0
  return (
    <svg aria-hidden="true" viewBox="0 0 32 32" className="absolute inset-0 size-8 -rotate-90">
      <circle
        cx="16"
        cy="16"
        r={RING_RADIUS}
        fill="none"
        stroke="var(--border-standard)"
        strokeWidth="2"
        strokeDasharray={known ? undefined : '2 3.5'}
      />
      {known && (
        <circle
          cx="16"
          cy="16"
          r={RING_RADIUS}
          fill="none"
          stroke="var(--accent-primary)"
          strokeWidth="2"
          strokeLinecap="round"
          strokeDasharray={`${filled * RING_LENGTH} ${RING_LENGTH}`}
        />
      )}
    </svg>
  )
}

interface QuotaRailProps {
  agents: AssistantAgent[]
  quota: UsageSnapshot[] | undefined
  active: AssistantAgentId | null
  onSelect: (agent: AssistantAgentId) => void
  onDragStart: () => void
  buttonRef: (agent: AssistantAgentId, element: HTMLButtonElement | null) => void
}

export function QuotaRail({ agents, quota, active, onSelect, onDragStart, buttonRef }: QuotaRailProps) {
  return (
    <nav aria-label="Agents" className="flex w-14 shrink-0 flex-col items-center">
      {/* The rail has no title bar; this strip is the handle that moves it. */}
      <div
        data-testid="assistant-rail-drag"
        aria-hidden="true"
        onMouseDown={onDragStart}
        className="flex h-3 w-full shrink-0 cursor-grab items-center justify-center"
      >
        <span className="h-0.5 w-4 rounded-full bg-[var(--border-standard)]" />
      </div>
      <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-0.5 overflow-y-auto pb-1 [scrollbar-width:none]">
        {agents.map((agent) => {
          const snapshot = agent.quotaProvider ? quota?.find(s => s.provider === agent.quotaProvider) : undefined
          const percent = railPercent(snapshot)
          const selected = active === agent.agent
          const pending = agent.pendingSessions
          const quotaText = percent == null ? 'quota unknown' : `${Math.round(percent)}% used`
          const pendingText = pending > 0 ? `, ${pending} waiting on approval` : ''
          return (
            <button
              key={agent.agent}
              ref={element => buttonRef(agent.agent, element)}
              type="button"
              aria-pressed={selected}
              aria-label={agent.agent === 't3code' ? `T3 Code, ${agent.sessions.length} ${agent.sessions.length === 1 ? 'session' : 'sessions'}${pendingText}` : `${agent.displayName}, ${quotaText}${pendingText}`}
              onClick={() => onSelect(agent.agent)}
              className={cn(
                'relative flex h-14 w-[52px] shrink-0 flex-col items-center justify-center gap-0.5 rounded-lg transition-[background-color] duration-150',
                'hover:bg-[var(--bg-hover)] focus-visible:outline focus-visible:outline-1 focus-visible:outline-[var(--border-accent)]',
                selected && 'bg-[var(--bg-surface)]',
              )}
            >
              <span className="relative flex size-8 items-center justify-center text-[var(--text-primary)]">
                <QuotaRing percent={percent} />
                {agent.quotaProvider
                  ? <ProviderGlyph id={agent.quotaProvider} size={15} />
                  : <span className="text-[11px] font-[510]">{agent.agent === 't3code' ? 'T3' : agent.displayName.slice(0, 1)}</span>}
              </span>
              <span className="font-mono-theme text-[10px] tabular-nums leading-none text-[var(--text-tertiary)]">
                {agent.agent === 't3code' ? agent.sessions.length : (percent == null ? '—' : `${Math.round(percent)}%`)}
              </span>
              {pending > 0 && (
                <span
                  data-testid={`assistant-badge-${agent.agent}`}
                  aria-hidden="true"
                  className="absolute right-0.5 top-0.5 flex h-3.5 min-w-3.5 items-center justify-center rounded-full bg-[var(--accent-signal)] px-1 text-[9px] font-[590] tabular-nums leading-none text-[var(--bg-deep)]"
                >
                  {pending}
                </span>
              )}
            </button>
          )
        })}
      </div>
    </nav>
  )
}
