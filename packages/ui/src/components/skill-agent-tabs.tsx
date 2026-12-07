import { useId } from 'react'

import { AgentGlyph } from './agent-glyph'
import { AGENT_SCOPES } from '@/hooks/use-skill-usage'
import {
  formatShare,
  formatUses,
  RANK_SHADES,
} from '@/lib/skill-usage'
import { cn } from '@/lib/utils'
import { REGISTERED_ORIGINS } from '@/state/sources'

import type { AgentScope } from '@/hooks/use-skill-usage'
import type { UsageSummary } from '@/lib/skill-usage'
import type { Origin } from '@ohmyc/shared'
import type { KeyboardEvent } from 'react'

const numberFormatter = new Intl.NumberFormat('en-US')
export const AGENT_LABELS: Record<AgentScope, string> = { all: 'All agents', codex: 'Codex', claude: 'Claude', opencode: 'OpenCode' }
const ARROW_STEPS: Partial<Record<string, number>> = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }

function skillCount(count: number): string {
  return `${numberFormatter.format(count)} ${count === 1 ? 'skill' : 'skills'}`
}

interface SkillAgentTabsProperties {
  /** The selected scope, or null when a saved selection spans several agents. */
  value: AgentScope | null
  totals: Partial<Record<AgentScope, UsageSummary>>
  onChange: (scope: AgentScope) => void
}

/** Agent scope for the Skills page; each tab shows that agent's recorded uses and share. */
export function SkillAgentTabs({ value, totals, onChange }: SkillAgentTabsProperties) {
  const descriptionId = useId()
  const allUses = totals.all?.uses ?? 0
  const byUses = REGISTERED_ORIGINS.toSorted((a, b) => (totals[b]?.uses ?? 0) - (totals[a]?.uses ?? 0))
  const shadeOf = (origin: Origin) => RANK_SHADES[byUses.indexOf(origin)]
  const shareOf = (origin: Origin) => (allUses > 0 ? (totals[origin]?.uses ?? 0) / allUses : 0)

  const moveSelection = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = ARROW_STEPS[event.key]
    if (!step) {
      return
    }
    event.preventDefault()
    const next = AGENT_SCOPES[(AGENT_SCOPES.indexOf(value ?? 'all') + step + AGENT_SCOPES.length) % AGENT_SCOPES.length]
    onChange(next)
    event.currentTarget.querySelector<HTMLElement>(`[data-agent-scope="${next}"]`)?.focus()
  }

  return (
    <div
      role="radiogroup"
      aria-label="Agent"
      onKeyDown={moveSelection}
      className="mb-4 grid grid-cols-2 overflow-hidden rounded-lg border border-[var(--border-standard)] bg-[var(--surface-raised)] md:grid-cols-4"
    >
      {AGENT_SCOPES.map((scope) => {
        const checked = scope === value
        const summary = totals[scope]
        const share = scope === 'all' ? null : shareOf(scope)
        const detail = summary
          ? [scope === 'all' ? 'uses' : allUses > 0 && `${formatShare(share!)} of uses`, skillCount(summary.skills)].filter(Boolean).join(' · ')
          : '\u00A0'
        const description = summary
          ? [formatUses(summary.uses), share !== null && allUses > 0 && `${formatShare(share)} of all uses`, skillCount(summary.skills)].filter(Boolean).join(', ')
          : 'Loading usage'

        return (
          <button
            key={scope}
            type="button"
            role="radio"
            aria-checked={checked}
            aria-label={AGENT_LABELS[scope]}
            aria-describedby={`${descriptionId}-${scope}`}
            tabIndex={scope === (value ?? 'all') ? 0 : -1}
            data-agent-scope={scope}
            onClick={() => onChange(scope)}
            className={cn(
              'relative grid cursor-pointer gap-[7px] border-[var(--border-subtle)] px-4 py-3.5 text-left transition-colors duration-[120ms] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-hover)] focus-visible:ring-inset',
              // Hairlines between cells in the 2 × 2 layout, then in the single row.
              'even:border-l [&:nth-child(n+3)]:border-t md:border-l md:first:border-l-0 md:[&:nth-child(n+3)]:border-t-0',
              checked ? 'bg-white/[0.04] shadow-[inset_0_-2px_0_var(--accent-primary)]' : 'pointer-fine:hover:bg-white/[0.025]',
            )}
          >
            <span id={`${descriptionId}-${scope}`} className="sr-only">{description}</span>
            <span
              aria-hidden="true"
              className={cn(
                'inline-flex items-center gap-[7px] font-mono text-[11px] font-[510] tracking-[.08em] uppercase',
                checked ? 'text-[var(--text-primary)]' : 'text-[var(--text-tertiary)]',
              )}
            >
              {scope === 'all' ? null : <AgentGlyph name={scope} size={12} />}
              {AGENT_LABELS[scope]}
            </span>
            <span
              aria-hidden="true"
              className={cn('font-mono text-[22px] leading-none font-[510] tabular-nums', checked ? 'text-[var(--text-primary)]' : 'text-[var(--text-secondary)]')}
            >
              {summary ? numberFormatter.format(summary.uses) : '—'}
            </span>
            <span aria-hidden="true" className="truncate font-mono text-[10.5px] text-[var(--text-quaternary)]">{detail}</span>
            <span aria-hidden="true" className="flex h-1 gap-0.5 overflow-hidden rounded-full bg-white/[0.06]" data-agent-share>
              {scope === 'all'
                ? byUses.map(origin => (
                    <span key={origin} className="h-full bg-[var(--accent-primary)]" style={{ flexGrow: totals[origin]?.uses ?? 0, opacity: shadeOf(origin) }} />
                  ))
                : <span className="h-full rounded-full bg-[var(--accent-primary)]" style={{ width: `${share! * 100}%`, opacity: shadeOf(scope) }} />}
            </span>
          </button>
        )
      })}
    </div>
  )
}
