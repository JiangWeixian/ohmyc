import { useId } from 'react'

import { SkillSourceText } from './skill-source-text'
import { UsageSparkline } from './usage-sparkline'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  changeLabel,
  entryDescription,
  lastUsedLabel,
  skillSource,
  sourceTitle,
} from '@/lib/skill-activity'
import { estimateTokens, formatTokenCount } from '@/lib/skill-usage'
import { cn } from '@/lib/utils'

import type { ActivityTier, SkillEntry } from '@/lib/skill-activity'
import type { Skill } from '@ohmyc/shared'
import type { ReactNode } from 'react'

const numberFormatter = new Intl.NumberFormat('en-US')
// Below sm the trend column and descriptions hide and the number columns narrow, so names keep their room;
// the Source column joins from md.
const ROW_GRID = 'grid grid-cols-[minmax(0,1fr)_64px_40px] items-center gap-3 px-[18px] sm:grid-cols-[minmax(0,1fr)_112px_92px_64px] sm:gap-4 md:grid-cols-[minmax(0,1fr)_140px_112px_92px_64px]'
const ROW_HOVER = 'cursor-pointer transition-colors duration-[120ms] pointer-fine:hover:bg-white/[0.025] active:bg-white/[0.04]'

const uses = (entry: SkillEntry) => entry.usage?.uses ?? 0
const byRecency = (a: SkillEntry, b: SkillEntry) => a.weeksSinceUse! - b.weeksSinceUse! || uses(b) - uses(a)

const TIERS: readonly ActivityTier[] = ['active', 'fading', 'dormant', 'never']
const TIER_NAMES: Record<ActivityTier, string> = { active: 'Active', fading: 'Fading', dormant: 'Dormant', never: 'Never used' }
const SUMMARY_LABELS: Record<ActivityTier, string> = { active: 'active', fading: 'fading', dormant: 'dormant', never: 'never used' }

/** What a tier means; Never used's advice depends on whether one agent or all of them is selected. */
function tierExplanation(tier: ActivityTier, agentLabel: string | null): string {
  switch (tier) {
    case 'active': {
      return 'Used in the last 4 weeks. Sorted by recent 4-week usage, with a comparison against the previous 4 weeks.'
    }
    case 'fading': {
      return 'Last used 4–11 weeks ago. These skills have not appeared in recent sessions.'
    }
    case 'dormant': {
      return 'No recorded use for 12 weeks or more. Historical usage is still preserved.'
    }
    case 'never': {
      return agentLabel
        ? `Installed but no recorded use in ${agentLabel} sessions. Check other agents before uninstalling.`
        : 'Installed but no agent has a recorded use of it.'
    }
  }
}

interface TierPanelProperties {
  tier: ActivityTier
  count: number
  rule: string
  children: ReactNode
}

// The rule beside the heading already says what the tier means, so the heading needs no tooltip.
function TierPanel({ tier, count, rule, children }: TierPanelProperties) {
  const headingId = useId()
  return (
    <section aria-labelledby={headingId} className="overflow-hidden rounded-lg border border-[var(--border-standard)] bg-[var(--surface-raised)]">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 px-[18px] pt-3.5 pb-2.5">
        <h3 id={headingId} className="font-mono text-[11px] font-[510] tracking-[.1em] text-[var(--text-secondary)] uppercase">
          {TIER_NAMES[tier]}{' '}<span className="ml-1 text-[var(--text-primary)]">{numberFormatter.format(count)}</span>
        </h3>
        <span className="font-mono text-[11px] text-[var(--text-quaternary)]">{rule}</span>
      </div>
      {children}
    </section>
  )
}

interface TierRowProperties {
  entry: SkillEntry
  metric: ReactNode
  onOpen: (skill: Skill) => void
}

/** One Active or Fading skill: name and description on one line, trend, a tier metric, and all-time uses. */
function TierRow({ entry, metric, onOpen }: TierRowProperties) {
  const cells = (
    <>
      <span className="flex min-w-0 items-baseline gap-2.5 overflow-hidden whitespace-nowrap">
        <span className="min-w-0 truncate font-display text-[13px] font-[590] text-[var(--text-primary)] sm:shrink-0 sm:overflow-visible">{entry.name}</span>
        <span className="hidden min-w-0 truncate text-[12px] text-[var(--text-tertiary)] sm:block">{entryDescription(entry)}</span>
      </span>
      <SkillSourceText source={skillSource(entry)} className="hidden md:block" />
      <span className="hidden sm:block">
        <UsageSparkline trend={entry.trend} width={96} height={20} />
      </span>
      <span className="text-right">{metric}</span>
      <span className="text-right font-mono text-[12.5px] text-[var(--text-tertiary)] tabular-nums">{numberFormatter.format(uses(entry))}</span>
    </>
  )
  const rowClass = cn(ROW_GRID, 'group min-h-10 w-full border-t border-[var(--border-subtle)] text-left')
  // A name the folder scan didn't find has no detail page, so its row is not a link.
  if (!entry.skill) {
    return <li className={rowClass}>{cells}</li>
  }
  const skill = entry.skill
  return (
    <li>
      <button type="button" aria-label={`Open ${entry.name}`} onClick={() => onOpen(skill)} className={cn(rowClass, ROW_HOVER)}>
        {cells}
      </button>
    </li>
  )
}

function ColumnLabels({ metric }: { metric: string }) {
  return (
    <div aria-hidden="true" className={cn(ROW_GRID, 'h-7 border-t border-[var(--border-subtle)] font-mono text-[9.5px] font-[510] tracking-[.08em] text-[var(--text-quaternary)] uppercase')}>
      <span>Skill</span>
      <span className="hidden md:block">Source</span>
      <span className="hidden sm:block">12 weeks</span>
      <span className="text-right">{metric}</span>
      <span className="text-right">All time</span>
    </div>
  )
}

interface SkillActivityTiersProperties {
  entries: SkillEntry[]
  /** The selected agent's name, or null for all agents. */
  agentLabel: string | null
  onOpen: (skill: Skill) => void
}

/** Every skill, grouped by when it was last used (DESIGN.md → Library pages, prototype B). */
export function SkillActivityTiers({ entries, agentLabel, onOpen }: SkillActivityTiersProperties) {
  const active = entries.filter(entry => entry.tier === 'active').toSorted((a, b) => b.last4 - a.last4 || uses(b) - uses(a))
  const fading = entries.filter(entry => entry.tier === 'fading').toSorted(byRecency)
  const dormant = entries.filter(entry => entry.tier === 'dormant').toSorted(byRecency)
  const never = entries.filter(entry => entry.tier === 'never').toSorted((a, b) => a.name.localeCompare(b.name))
  const neverTokens = never.reduce((total, entry) => total + estimateTokens(entry.skill?.content ?? ''), 0)
  const counts: Record<ActivityTier, number> = { active: active.length, fading: fading.length, dormant: dormant.length, never: never.length }

  return (
    <section aria-labelledby="all-skills-heading" className="mt-12">
      <div className="mb-4 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h2 id="all-skills-heading" className="font-mono text-[11px] font-[510] tracking-[.1em] text-[var(--text-secondary)] uppercase">
          All skills · {numberFormatter.format(entries.length)}
        </h2>
        <span className="font-mono text-[11px] text-[var(--text-quaternary)]">
          {TIERS.map((tier, index) => (
            <span key={tier}>
              {index > 0 && ' · '}
              <Tooltip delayDuration={150}>
                <TooltipTrigger asChild>
                  <span tabIndex={0} className="cursor-help rounded-sm focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-hover)]">
                    <span className="text-[var(--text-secondary)]">{numberFormatter.format(counts[tier])}</span> {SUMMARY_LABELS[tier]}
                  </span>
                </TooltipTrigger>
                <TooltipContent side="bottom">{tierExplanation(tier, agentLabel)}</TooltipContent>
              </Tooltip>
            </span>
          ))}
        </span>
      </div>
      <div className="grid gap-3.5">
        {active.length > 0 && (
          <TierPanel tier="active" count={active.length} rule="Used in the last 4 weeks">
            <ColumnLabels metric="Last 4 wk" />
            <ul>
              {active.map(entry => (
                <TierRow
                  key={entry.key}
                  entry={entry}
                  onOpen={onOpen}
                  metric={(
                    <>
                      <span className="font-mono text-[12.5px] font-[510] text-[var(--text-primary)] tabular-nums">{numberFormatter.format(entry.last4)}</span>
                      {' '}
                      <span className="font-mono text-[10.5px] text-[var(--text-tertiary)]">{changeLabel(entry.last4, entry.prev4)}</span>
                    </>
                  )}
                />
              ))}
            </ul>
          </TierPanel>
        )}
        {fading.length > 0 && (
          <TierPanel tier="fading" count={fading.length} rule="Last used 4 to 11 weeks ago">
            <ColumnLabels metric="Last used" />
            <ul>
              {fading.map(entry => (
                <TierRow
                  key={entry.key}
                  entry={entry}
                  onOpen={onOpen}
                  metric={<span className="font-mono text-[11px] text-[var(--text-secondary)]">{lastUsedLabel(entry.weeksSinceUse!)}</span>}
                />
              ))}
            </ul>
          </TierPanel>
        )}
        {dormant.length > 0 && (
          <TierPanel tier="dormant" count={dormant.length} rule="Nothing in 12 weeks or more">
            <ul className="flex flex-wrap gap-x-2 gap-y-1.5 px-[18px] pt-0.5 pb-3.5">
              {dormant.map((entry) => {
                const source = skillSource(entry)
                const detail = (
                  <span className="font-mono text-[10.5px] font-normal text-[var(--text-quaternary)]">
                    {source ? `${source.label} · ` : ''}{lastUsedLabel(entry.weeksSinceUse!)} · {numberFormatter.format(uses(entry))}
                  </span>
                )
                const title = entryDescription(entry) ?? (source ? sourceTitle(source) : undefined)
                const pill = 'inline-flex h-[26px] items-center gap-[7px] rounded-full border px-2.5 text-[12px] font-[510]'
                const skill = entry.skill
                return (
                  <li key={entry.key}>
                    {skill
                      ? (
                          <button
                            type="button"
                            aria-label={`Open ${entry.name}`}
                            title={title}
                            onClick={() => onOpen(skill)}
                            className={cn(pill, 'cursor-pointer border-[var(--border-primary)] text-[var(--text-secondary)] pointer-fine:hover:border-[var(--border-tertiary)] pointer-fine:hover:text-[var(--text-primary)]')}
                          >
                            {entry.name}{detail}
                          </button>
                        )
                      : <span title={title} className={cn(pill, 'border-dashed border-[var(--border-primary)] text-[var(--text-tertiary)]')}>{entry.name}{detail}</span>}
                  </li>
                )
              })}
            </ul>
          </TierPanel>
        )}
        {never.length > 0 && (
          <TierPanel tier="never" count={never.length} rule={agentLabel ? `No recorded use in ${agentLabel} sessions` : 'No recorded use by any agent'}>
            <ul className="grid grid-cols-1 border-t border-[var(--border-subtle)] sm:grid-cols-2 lg:grid-cols-3">
              {never.map((entry) => {
                const skill = entry.skill!
                const source = skillSource(entry)
                return (
                  <li key={entry.key}>
                    <button
                      type="button"
                      aria-label={`Open ${entry.name}`}
                      title={[entryDescription(entry), source && sourceTitle(source)].filter(Boolean).join('\n')}
                      onClick={() => onOpen(skill)}
                      className={cn('flex w-full min-w-0 items-baseline justify-between gap-2.5 border-b border-[var(--border-subtle)] px-[18px] py-[9px] text-left', ROW_HOVER)}
                    >
                      <span className="truncate font-display text-[12.5px] font-[510] text-[var(--text-secondary)]">{entry.name}</span>
                      <span className="max-w-[55%] shrink-0 truncate font-mono text-[10px] text-[var(--text-quaternary)]">
                        {source ? `${source.label} · ` : ''}{formatTokenCount(estimateTokens(skill.content))}
                      </span>
                    </button>
                  </li>
                )
              })}
            </ul>
            <p className="px-[18px] pt-2.5 pb-3 text-[12px] text-[var(--text-tertiary)]">
              {numberFormatter.format(never.length)} installed {never.length === 1 ? 'skill' : 'skills'}, {formatTokenCount(neverTokens)} tokens of skill text, with no recorded use{agentLabel ? ` in ${agentLabel} sessions.` : '. Candidates to uninstall.'}
            </p>
          </TierPanel>
        )}
      </div>
    </section>
  )
}
