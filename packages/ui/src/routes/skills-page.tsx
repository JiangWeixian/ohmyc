import { useMemo } from 'react'
import { useNavigate } from 'react-router-dom'

import { SkillLibrary } from '@/components/skill-library'
import { SkillUsageLeaderboard } from '@/components/skill-usage-leaderboard'
import { useSkillUsage } from '@/hooks/use-skill-usage'
import { useSkills } from '@/hooks/use-skills'
import { skillDetailPath } from '@/lib/skill-detail-route'
import { REGISTERED_ORIGINS, useSources } from '@/state/sources'

import type { Origin } from '@ohmyc/shared'

export function SkillsPage() {
  const navigate = useNavigate()
  const { data: skills, isError: isSkillsError } = useSkills()
  const { data: usage, isError: isUsageError } = useSkillUsage()
  const selectedOrigins = useSources(state => state.selected)
  const setSelectedOrigins = useSources(state => state.set)
  const selectedAgent = selectedOrigins.size === REGISTERED_ORIGINS.length ? 'all' : [...selectedOrigins][0]

  const usageByName = useMemo(
    () => new Map((usage ?? []).map(item => [item.name, item])),
    [usage],
  )
  const { totalUses, usedSkillCount } = useMemo(() => {
    const recorded = (usage ?? []).filter(item => item.uses > 0)
    return { totalUses: recorded.reduce((sum, item) => sum + item.uses, 0), usedSkillCount: recorded.length }
  }, [usage])
  const topSkills = useMemo(() => {
    // Usage is keyed by name, so duplicate installs of one name share a count; rank only the first copy.
    const seen = new Set<string>()
    return (skills ?? [])
      .filter(skill => !seen.has(skill.id) && seen.add(skill.id))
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
      <header className="mb-8 flex items-start justify-between gap-4">
        <div>
          <h1 className="deco-title-shadow font-display text-[31px] leading-[1.15] font-[510] tracking-[-0.02em] text-[var(--text-primary)]">Skills</h1>
          <p className="mt-2 max-w-2xl text-[14px] leading-[1.65] text-[var(--text-tertiary)] text-pretty">
            Your three most-used skills, ranked by recorded sessions, followed by every skill OhMyC found locally. Move across a chart to inspect its twelve-week history.
          </p>
        </div>
        <label className="flex shrink-0 items-center gap-2 font-mono text-[11px] text-[var(--text-tertiary)]">
          Agent
          <select
            aria-label="Agent"
            className="h-8 rounded-md border border-[var(--border-standard)] bg-[var(--surface-raised)] px-2 font-sans text-[12px] text-[var(--text-secondary)]"
            value={selectedAgent}
            onChange={event => setSelectedOrigins(event.target.value === 'all' ? [...REGISTERED_ORIGINS] : [event.target.value as Origin])}
          >
            <option value="all">All agents</option>
            <option value="codex">Codex</option>
            <option value="claude">Claude</option>
            <option value="opencode">OpenCode</option>
          </select>
        </label>
      </header>

      {topSkills.length === 0
        ? (
        <div className="grid gap-2 rounded-lg border border-[var(--border-standard)] px-6 py-14 text-center">
          <strong className="text-[16px] font-[510] text-[var(--text-primary)]">No skills found</strong>
          <span className="text-[13px] text-[var(--text-tertiary)]">Install a skill or enable another local source to see it here.</span>
        </div>
          )
        : (
        <>
          <SkillUsageLeaderboard
            entries={topSkills}
            totalUses={totalUses}
            skillCount={usedSkillCount}
            onOpen={skill => navigate(skillDetailPath({ id: skill.id, locatorId: skill.locatorId }))}
          />
          <SkillLibrary
            skills={skills}
            usageByName={usageByName}
            onOpen={skill => navigate(skillDetailPath({ id: skill.id, locatorId: skill.locatorId }))}
          />
        </>
          )}
    </div>
  )
}
