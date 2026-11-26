import { Sparkles } from 'lucide-react'
import { useState } from 'react'

import { SkillUsageChart } from './skill-usage-chart'
import { buildUsageSeries } from '@/lib/skill-usage'
import { cn } from '@/lib/utils'

import type { SkillUsage } from '@/lib/skill-usage'
import type { Skill } from '@ohmyc/shared'

const GHOST_RANKS = ['I', 'II', 'III']

interface SkillUsageCardProperties {
  skill: Skill
  usage?: SkillUsage
  rank: number
  onOpen: () => void
}

export function SkillUsageCard({ skill, usage, rank, onOpen }: SkillUsageCardProperties) {
  const name = (typeof skill.frontmatter.name === 'string' && skill.frontmatter.name) || skill.id
  const description = (typeof skill.frontmatter.description === 'string' && skill.frontmatter.description) || 'No description provided.'
  const uses = usage?.uses ?? 0
  const [now] = useState(() => new Date())
  const trend = usage ? buildUsageSeries(usage.weekly, now) : []

  return (
    <article className="overflow-hidden rounded-lg border border-[var(--border-standard)] bg-[var(--surface-raised)] transition-colors duration-150 hover:border-[var(--border-hover)]">
      <button
        type="button"
        aria-label={`Open ${name}`}
        onClick={onOpen}
        className="relative block w-full cursor-pointer px-6 pt-6 pb-5 text-left"
      >
        <span
          aria-label={`Rank ${rank}`}
          className={cn(
            'absolute top-[17px] right-5 font-serif text-[31px] leading-none font-normal italic',
            rank === 1 ? 'text-[var(--text-primary)] opacity-88' : 'text-[var(--text-quaternary)] opacity-48',
          )}
        >
          {GHOST_RANKS[rank - 1] ?? String(rank)}
        </span>
        <div className="flex items-start gap-3.5 pr-8">
          <span className="flex size-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--text-primary)] text-[var(--bg-marketing)]">
            <Sparkles size={18} />
          </span>
          <div className="min-w-0 flex-1 pt-0.5">
            <div className="truncate font-display text-[15px] font-[590] text-[var(--text-primary)]" title={name}>{name}</div>
            <div className="mt-1 font-mono text-[10px] text-[var(--text-quaternary)]">{skill.scope ?? 'user'} · skill</div>
          </div>
        </div>
        <p className="mt-4 min-h-[62px] text-[13px] leading-[1.58] text-[var(--text-secondary)] line-clamp-3">{description}</p>
      </button>
      <SkillUsageChart trend={trend} uses={uses} />
    </article>
  )
}
