import { Sparkles } from 'lucide-react'
import { useId, useState } from 'react'

import {
  buildUsageSeries,
  formatUses,
  usageGeometry,
} from '@/lib/skill-usage'
import { cn } from '@/lib/utils'

import type { SkillUsage, SkillUsagePoint } from '@/lib/skill-usage'
import type { Skill } from '@ohmyc/shared'

const numberFormatter = new Intl.NumberFormat('en-US')
const SPARK_BOX = { width: 148, height: 30, pad: 3 }
// Share hides below lg, trend below sm (DESIGN.md decision 2026-11-29).
const ROW_GRID = 'grid grid-cols-[28px_minmax(0,1fr)_52px] items-center gap-3.5 px-5 sm:grid-cols-[36px_minmax(0,1fr)_148px_64px] sm:gap-5 lg:grid-cols-[44px_minmax(0,1.7fr)_minmax(140px,1fr)_148px_64px]'

export interface LeaderboardEntry {
  skill: Skill
  usage?: SkillUsage
}

interface SkillUsageLeaderboardProperties {
  entries: LeaderboardEntry[]
  totalUses: number
  skillCount: number
  onOpen: (skill: Skill) => void
}

function formatShare(share: number): string {
  return share > 0 && share < 0.01 ? '<1%' : `${Math.round(share * 100)}%`
}

function plural(count: number, word: string): string {
  return `${numberFormatter.format(count)} ${word}${count === 1 ? '' : 's'}`
}

// Accent opacity per rank, shared by the strip segments and each row's share bar so rows double as the key.
const RANK_SHADES = [0.92, 0.56, 0.32]
const OTHERS_HATCH = 'repeating-linear-gradient(135deg, var(--text-quaternary) 0 1.5px, transparent 1.5px 4px)'

function skillName(skill: Skill): string {
  return (typeof skill.frontmatter.name === 'string' && skill.frontmatter.name) || skill.id
}

function entryKey(skill: Skill): string {
  return skill.locatorId ?? `${skill.source ?? 'local'}:${skill.scope ?? 'global'}:${skill.pluginId ?? 'none'}:${skill.id}`
}

function UsageSparkline({ trend }: { trend: SkillUsagePoint[] }) {
  const gradientId = useId()
  const [activeIndex, setActiveIndex] = useState<number | null>(null)
  if (trend.length === 0) {
    return <span className="font-mono text-[10px] text-[var(--text-quaternary)]">No recorded activity</span>
  }
  const chart = usageGeometry(trend, SPARK_BOX)
  const active = activeIndex === null ? null : chart.points[activeIndex]

  return (
    <span
      className="relative block h-[30px] w-[148px] cursor-crosshair touch-pan-y"
      data-usage-sparkline
      onPointerMove={(event) => {
        const bounds = event.currentTarget.getBoundingClientRect()
        if (bounds.width > 0) {
          const ratio = (event.clientX - bounds.left) / bounds.width
          setActiveIndex(Math.max(0, Math.min(trend.length - 1, Math.round(ratio * (trend.length - 1)))))
        }
      }}
      onPointerLeave={() => setActiveIndex(null)}
    >
      <span
        aria-hidden="true"
        className={cn(
          'pointer-events-none absolute right-0 bottom-full mb-1 font-mono text-[10px] whitespace-nowrap text-[var(--text-secondary)] transition-opacity [transition-duration:120ms]',
          active ? 'opacity-100' : 'opacity-0',
        )}
      >
        {active ? `${formatUses(active.uses)} · ${trend[activeIndex!].week}` : ''}
      </span>
      <svg
        width={SPARK_BOX.width}
        height={SPARK_BOX.height}
        viewBox={`0 0 ${SPARK_BOX.width} ${SPARK_BOX.height}`}
        className="block overflow-visible opacity-70 transition-opacity duration-150 group-hover:opacity-95"
        aria-hidden="true"
      >
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="var(--accent-primary)" stopOpacity=".28" />
            <stop offset=".6" stopColor="var(--accent-primary)" stopOpacity=".1" />
            <stop offset="1" stopColor="var(--accent-primary)" stopOpacity=".02" />
          </linearGradient>
        </defs>
        <path d={chart.area} fill={`url(#${gradientId})`} />
        <path d={chart.line} className="fill-none stroke-[var(--accent-primary)] stroke-[1.5]" strokeLinecap="round" strokeLinejoin="round" />
        {active
          ? (
              <g>
                <line x1={active.x} x2={active.x} y1="0" y2={SPARK_BOX.height} className="stroke-[var(--text-quaternary)]" />
                <circle cx={active.x} cy={active.y} r="3.5" className="fill-[var(--accent-primary)] stroke-[var(--surface-raised)] stroke-[2.5]" />
              </g>
            )
          : null}
        <circle cx={chart.points.at(-1)!.x} cy={chart.points.at(-1)!.y} r="2.5" className="fill-[var(--accent-primary)]" />
      </svg>
    </span>
  )
}

interface ShareStripProperties {
  entries: LeaderboardEntry[]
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
    .map((entry, index) => ({ key: entryKey(entry.skill), label: skillName(entry.skill), uses: entry.usage?.uses ?? 0, shade: RANK_SHADES[index] }))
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

interface LeaderboardRowProperties extends LeaderboardEntry {
  rank: number
  shade?: number
  totalUses: number
  now: Date
  onOpen: () => void
}

function LeaderboardRow({ skill, usage, rank, shade, totalUses, now, onOpen }: LeaderboardRowProperties) {
  const detailId = useId()
  const name = skillName(skill)
  const description = (typeof skill.frontmatter.description === 'string' && skill.frontmatter.description) || 'No description provided.'
  const uses = usage?.uses ?? 0
  const share = totalUses > 0 ? uses / totalUses : 0
  const trend = usage ? buildUsageSeries(usage.weekly, now) : []

  return (
    <button
      type="button"
      aria-label={`Open ${name}`}
      aria-describedby={detailId}
      onClick={onOpen}
      className={cn(
        ROW_GRID,
        'group relative min-h-[72px] w-full cursor-pointer border-t border-[var(--border-subtle)] text-left transition-colors duration-[120ms] pointer-fine:hover:bg-white/[0.025] active:bg-white/[0.04]',
      )}
    >
      <span id={detailId} className="sr-only">
        Rank {rank}, {formatUses(uses)}, {formatShare(share)} of all recorded uses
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
        <span className="flex size-7 shrink-0 items-center justify-center rounded-[7px] bg-[var(--text-primary)] text-[var(--bg-marketing)]">
          <Sparkles size={14} />
        </span>
        <span className="min-w-0">
          <span className="block truncate font-display text-[14px] font-[590] text-[var(--text-primary)]" title={name}>{name}</span>
          <span className="mt-[3px] block truncate text-[12px] text-[var(--text-tertiary)]">{description}</span>
        </span>
      </span>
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
    </button>
  )
}

export function SkillUsageLeaderboard({ entries, totalUses, skillCount, onOpen }: SkillUsageLeaderboardProperties) {
  const headingId = useId()
  const [now] = useState(() => new Date())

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
        <span className="hidden lg:block">Share of all uses</span>
        <span className="hidden sm:block">12-week trend</span>
        <span className="text-right">Uses</span>
      </div>
      <ol>
        {entries.map(({ skill, usage }, index) => (
          <li key={entryKey(skill)}>
            <LeaderboardRow
              skill={skill}
              usage={usage}
              rank={index + 1}
              shade={RANK_SHADES[index]}
              totalUses={totalUses}
              now={now}
              onOpen={() => onOpen(skill)}
            />
          </li>
        ))}
      </ol>
    </section>
  )
}
