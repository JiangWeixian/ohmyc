import { Activity } from 'lucide-react'
import { useState } from 'react'
import { useParams, useSearchParams } from 'react-router-dom'

import { MarkdownRenderer } from '@/components/markdown-renderer'
import { SkillUsageChart } from '@/components/skill-usage-chart'
import { useSkillUsage } from '@/hooks/use-skill-usage'
import { useSkill } from '@/hooks/use-skills'
import { frontmatterText } from '@/lib/frontmatter'
import { usageForSkill } from '@/lib/skill-activity'
import { buildUsageSeries, formatEstimatedTokens } from '@/lib/skill-usage'

const numberFormatter = new Intl.NumberFormat('en-US')

export function SkillDetailPage() {
  const { skillName = '' } = useParams()
  const [searchParams] = useSearchParams()
  const locatorId = searchParams.get('locatorId') ?? undefined
  const { data: skill, isLoading, isError } = useSkill({ name: skillName, locatorId })
  const { data: usageData, isError: isUsageError } = useSkillUsage()
  const [now] = useState(() => new Date())

  if (isLoading) {
    return <div className="py-16 text-[var(--text-tertiary)]">Loading skill…</div>
  }
  if (isError || isUsageError) {
    return <div className="py-16 text-[var(--text-tertiary)]">Failed to load skill usage.</div>
  }
  if (!skill) {
    return <div className="py-16 text-[var(--text-tertiary)]">Skill not found</div>
  }

  const name = frontmatterText(skill.frontmatter, 'name') || skill.id
  const description = frontmatterText(skill.frontmatter, 'description') || 'No description provided.'
  // Same matching as the Skills list, so a plugin skill recorded as `plugin:id` keeps its count here.
  const usage = usageForSkill(skill, usageData ?? [])
  const uses = usage?.uses ?? 0
  const trend = usage ? buildUsageSeries(usage.weekly, now) : []
  const weekLabels = trend.map(point => point.week)

  return (
    <div className="grid grid-cols-1 items-start gap-8 xl:grid-cols-[minmax(0,1fr)_320px]">
      <article className="order-2 min-w-0 rounded-lg border border-[var(--border-default)] bg-[var(--surface-raised)] p-9 xl:order-1">
        <MarkdownRenderer content={skill.content} />
      </article>

      <aside className="order-1 pt-1 xl:order-2 xl:sticky xl:top-6" aria-label="Skill usage summary">
        <header className="mb-6">
          <h1 className="deco-title-shadow font-display text-[25px] leading-[1.22] font-[510] break-words text-[var(--text-primary)]">{name}</h1>
          <p className="mt-3 text-[13px] leading-[1.65] text-[var(--text-tertiary)] text-pretty">{description}</p>
        </header>

        <Activity size={21} className="text-[var(--text-secondary)]" />
        <SkillUsageChart trend={trend} uses={uses} className="mt-4 h-[76px]" />
        {weekLabels.length > 0 && (
          <div className="mt-2 flex justify-between font-mono text-[9px] text-[var(--text-quaternary)]">
            <span>{weekLabels[0]}</span>
            {weekLabels.length > 1 && <span>{weekLabels[Math.ceil((weekLabels.length - 1) / 2)]}</span>}
            {weekLabels.length > 1 && <span>{weekLabels.at(-1)}</span>}
          </div>
        )}

        <div className="mt-6 grid grid-cols-2 gap-6">
          <div>
            <div className="font-mono text-[27px] leading-[1.1] font-[510] tracking-[-0.035em] text-[var(--text-primary)]">{numberFormatter.format(uses)}</div>
            <div className="mt-2 text-[11px] text-[var(--text-tertiary)]">Recorded uses</div>
          </div>
          <div>
            <div className="font-mono text-[27px] leading-[1.1] font-[510] tracking-[-0.035em] text-[var(--text-primary)]">{formatEstimatedTokens(skill.content)}</div>
            <div className="mt-2 text-[11px] text-[var(--text-tertiary)]">Estimated tokens</div>
          </div>
        </div>
      </aside>
    </div>
  )
}
