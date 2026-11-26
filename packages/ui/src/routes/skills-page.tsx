import { useMemo } from 'react'
import { useNavigate } from 'react-router-dom'

import { SkillUsageCard } from '@/components/skill-usage-card'
import { useSkillUsage } from '@/hooks/use-skill-usage'
import { useSkills } from '@/hooks/use-skills'
import { skillDetailPath } from '@/lib/skill-detail-route'

export function SkillsPage() {
  const navigate = useNavigate()
  const { data: skills, isError: isSkillsError } = useSkills()
  const { data: usage, isError: isUsageError } = useSkillUsage()

  const usageByName = useMemo(
    () => new Map((usage ?? []).map(item => [item.name, item])),
    [usage],
  )
  const topSkills = useMemo(() => {
    return (skills ?? [])
      .map(skill => ({ skill, usage: usageByName.get(skill.id) }))
      .toSorted((a, b) => (b.usage?.uses ?? 0) - (a.usage?.uses ?? 0))
      .slice(0, 3)
  }, [skills, usageByName])

  if (isSkillsError || isUsageError) {
    return <div className="py-16 text-center text-[var(--text-tertiary)]">Failed to load skill usage.</div>
  }
  if (!skills) {
    return null
  }

  return (
    <div>
      <header className="mb-8">
        <h1 className="deco-title-shadow font-display text-[31px] leading-[1.15] font-[510] tracking-[-0.02em] text-[var(--text-primary)]">Skills</h1>
        <p className="mt-2 max-w-2xl text-[14px] leading-[1.65] text-[var(--text-tertiary)] text-pretty">
          Your three most-used skills, ranked by recorded sessions. Move across a background chart to inspect its twelve-week history.
        </p>
      </header>

      {topSkills.length === 0
        ? (
        <div className="grid gap-2 rounded-lg border border-[var(--border-standard)] px-6 py-14 text-center">
          <strong className="text-[16px] font-[510] text-[var(--text-primary)]">No skills found</strong>
          <span className="text-[13px] text-[var(--text-tertiary)]">Install a skill or enable another local source to see it here.</span>
        </div>
          )
        : (
        <div id="skill-grid" className="grid grid-cols-1 gap-5 md:grid-cols-2 xl:grid-cols-3">
          {topSkills.map(({ skill, usage }, index) => (
            <SkillUsageCard
              key={skill.locatorId ?? `${skill.source ?? 'local'}:${skill.scope ?? 'global'}:${skill.pluginId ?? 'none'}:${skill.id}`}
              skill={skill}
              usage={usage}
              rank={index + 1}
              onOpen={() => navigate(skillDetailPath({ id: skill.id, locatorId: skill.locatorId }))}
            />
          ))}
        </div>
          )}
    </div>
  )
}
