import { Sparkles } from 'lucide-react'
import { useId } from 'react'

import { SkillSourceText } from './skill-source-text'
import { UsageSparkline } from './usage-sparkline'
import {
  entryDescription,
  skillSource,
  sourceTitle,
} from '@/lib/skill-activity'
import {
  formatShare,
  formatUses,
  RANK_SHADES,
} from '@/lib/skill-usage'
import { cn } from '@/lib/utils'

import type { SkillEntry } from '@/lib/skill-activity'
import type { Skill } from '@ohmyc/shared'

const numberFormatter = new Intl.NumberFormat('en-US')
// Share hides below lg, trend below sm (DESIGN.md decision 2026-11-29).
const ROW_GRID = 'grid grid-cols-[28px_minmax(0,1fr)_52px] items-center gap-3.5 px-5 sm:grid-cols-[36px_minmax(0,1fr)_148px_64px] sm:gap-5 lg:grid-cols-[44px_minmax(0,1.5fr)_132px_minmax(120px,1fr)_148px_64px]'

interface SkillUsageLeaderboardProperties {
  entries: SkillEntry[]
  totalUses: number
  skillCount: number
  onOpen: (skill: Skill) => void
}

function plural(count: number, word: string): string {
  return `${numberFormatter.format(count)} ${word}${count === 1 ? '' : 's'}`
}

const OTHERS_HATCH = 'repeating-linear-gradient(135deg, var(--text-quaternary) 0 1.5px, transparent 1.5px 4px)'

interface ShareStripProperties {
  entries: SkillEntry[]
  totalUses: number
  skillCount: number
}

interface ShareSegment {
  key: string
  label: string
  uses: number
  shade?: number
}

/** How much of all recorded skill usage the top skills cover, as one proportional bar. */
function ShareStrip({ entries, totalUses, skillCount }: ShareStripProperties) {
  const top = entries
    .map((entry, index) => ({ key: entry.key, label: entry.name, uses: entry.usage?.uses ?? 0, shade: RANK_SHADES[index] }))
    .filter(segment => segment.uses > 0)
  const topUses = top.reduce((sum, segment) => sum + segment.uses, 0)
  const otherUses = Math.max(0, totalUses - topUses)
  const otherCount = Math.max(0, skillCount - top.length)
  const segments: ShareSegment[] = otherUses > 0
    ? [...top, { key: 'others', label: `${numberFormatter.format(otherCount)} ${otherCount === 1 ? 'other' : 'others'}`, uses: otherUses }]
    : top
  const describe = (segment: ShareSegment) => `${segment.label} ${formatShare(segment.uses / totalUses)}`

  return (
    <div className="px-5 pb-4" data-share-strip>
      <div
        role="img"
        aria-label={`Share of ${plural(totalUses, 'recorded use')}: ${segments.map(segment => describe(segment)).join(', ')}`}
        className="group/strip flex h-2.5 gap-0.5"
      >
        {segments.map(segment => (
          <span
            key={segment.key}
            title={describe(segment)}
            className="h-full min-w-[3px] rounded-[2px] transition-opacity duration-[120ms] first:rounded-l-[4px] last:rounded-r-[4px] group-hover/strip:opacity-45 hover:!opacity-100"
            style={{
              flexGrow: segment.uses,
              background: segment.shade === undefined ? OTHERS_HATCH : 'var(--accent-primary)',
              opacity: segment.shade,
            }}
          />
        ))}
      </div>
      <div aria-hidden="true" className="mt-2.5 flex flex-wrap items-center gap-x-[18px] gap-y-1.5 font-mono text-[10.5px] text-[var(--text-tertiary)]">
        {segments.map(segment => (
          <span key={segment.key} className="inline-flex min-w-0 items-center gap-1.5">
            <span
              className="size-2 shrink-0 rounded-[2px]"
              style={{ background: segment.shade === undefined ? OTHERS_HATCH : 'var(--accent-primary)', opacity: segment.shade }}
            />
            <span className={cn('truncate', segment.shade !== undefined && 'font-[510] text-[var(--text-primary)]')}>{segment.label}</span>
            {formatShare(segment.uses / totalUses)}
          </span>
        ))}
        <span className="ml-auto">
          Top {top.length} cover <span className="font-[510] text-[var(--text-primary)]">{formatShare(topUses / totalUses)}</span>
        </span>
      </div>
    </div>
  )
}

interface LeaderboardRowProperties {
  entry: SkillEntry
  rank: number
  shade?: number
  totalUses: number
  onOpen: (skill: Skill) => void
}

function LeaderboardRow({ entry, rank, shade, totalUses, onOpen }: LeaderboardRowProperties) {
  const detailId = useId()
  const { name, skill, usage, trend } = entry
  const uses = usage?.uses ?? 0
  const share = totalUses > 0 ? uses / totalUses : 0
  const source = skillSource(entry)
  const description = entryDescription(entry)
  const rowClass = cn(ROW_GRID, 'group relative min-h-[72px] w-full border-t border-[var(--border-subtle)] text-left')
  const cells = (
    <>
      <span id={detailId} className="sr-only">
        Rank {rank}, {formatUses(uses)}, {formatShare(share)} of all recorded uses{source ? `. ${sourceTitle(source)}` : ''}
      </span>
      <span
        aria-hidden="true"
        className={cn(
          'font-sans text-[22px] leading-none tracking-[-.02em]',
          rank === 1 ? 'text-[var(--text-primary)] opacity-70' : 'text-[var(--text-quaternary)]',
        )}
      >
        {String(rank).padStart(2, '0')}
      </span>
      <span className="flex min-w-0 items-center gap-3">
        <span
          className={cn(
            'flex size-7 shrink-0 items-center justify-center rounded-[7px]',
            skill ? 'bg-[var(--text-primary)] text-[var(--bg-marketing)]' : 'border border-dashed border-[var(--border-primary)] text-[var(--text-quaternary)]',
          )}
        >
          <Sparkles size={14} />
        </span>
        <span className="min-w-0">
          <span className="block truncate font-display text-[14px] font-[590] text-[var(--text-primary)]" title={name}>{name}</span>
          {description === null
            // Below lg there is no Source column, so an uninstalled row shows its source here instead.
            ? source && <SkillSourceText source={source} className="mt-[3px] block lg:hidden" />
            : <span className="mt-[3px] block truncate text-[12px] text-[var(--text-tertiary)]">{description}</span>}
        </span>
      </span>
      <SkillSourceText source={source} className="hidden lg:block" />
      <span className="hidden gap-1.5 lg:grid" data-usage-share>
        <span className="relative h-1 overflow-hidden rounded-full bg-white/[0.06]">
          <span className="absolute inset-y-0 left-0 rounded-full bg-[var(--accent-primary)]" style={{ width: `${share * 100}%`, opacity: shade ?? 0.75 }} />
        </span>
        <span className="font-mono text-[10px] text-[var(--text-tertiary)]">
          <span className="font-[510] text-[var(--text-secondary)]">{formatShare(share)}</span> of total
        </span>
      </span>
      <span className="hidden sm:block">
        <UsageSparkline trend={trend} />
      </span>
      <span className="text-right font-mono text-[15px] font-[510] text-[var(--text-primary)] tabular-nums">
        {numberFormatter.format(uses)}
      </span>
    </>
  )

  // A name the folder scan didn't find has no detail page, so its row is not a link.
  if (!skill) {
    return <div role="group" aria-label={name} aria-describedby={detailId} className={rowClass}>{cells}</div>
  }
  return (
    <button
      type="button"
      aria-label={`Open ${name}`}
      aria-describedby={detailId}
      onClick={() => onOpen(skill)}
      className={cn(rowClass, 'cursor-pointer transition-colors duration-[120ms] pointer-fine:hover:bg-white/[0.025] active:bg-white/[0.04]')}
    >
      {cells}
    </button>
  )
}

export function SkillUsageLeaderboard({ entries, totalUses, skillCount, onOpen }: SkillUsageLeaderboardProperties) {
  const headingId = useId()

  return (
    <section
      id="skill-leaderboard"
      aria-labelledby={headingId}
      className="overflow-hidden rounded-lg border border-[var(--border-standard)] bg-[var(--surface-raised)]"
    >
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 px-5 pt-4 pb-3">
        <h2 id={headingId} className="font-mono text-[11px] font-[510] tracking-[.1em] text-[var(--text-secondary)] uppercase">
          Most used · all time
        </h2>
        <span className="font-mono text-[11px] text-[var(--text-quaternary)]">
          {plural(totalUses, 'recorded use')} across {plural(skillCount, 'skill')}
        </span>
      </div>
      {totalUses > 0 && <ShareStrip entries={entries} totalUses={totalUses} skillCount={skillCount} />}
      <div
        aria-hidden="true"
        className={cn(ROW_GRID, 'h-[30px] border-t border-[var(--border-subtle)] font-mono text-[9.5px] font-[510] tracking-[.08em] text-[var(--text-quaternary)] uppercase')}
      >
        <span>#</span>
        <span>Skill</span>
        <span className="hidden lg:block">Source</span>
        <span className="hidden lg:block">Share of all uses</span>
        <span className="hidden sm:block">12-week trend</span>
        <span className="text-right">Uses</span>
      </div>
      <ol>
        {entries.map((entry, index) => (
          <li key={entry.key}>
            <LeaderboardRow
              entry={entry}
              rank={index + 1}
              shade={RANK_SHADES[index]}
              totalUses={totalUses}
              onOpen={onOpen}
            />
          </li>
        ))}
      </ol>
    </section>
  )
}
