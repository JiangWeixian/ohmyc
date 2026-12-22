import { useMemo, useState } from 'react'
import { useNavigate } from 'react-router-dom'

import { SkillActivityTiers } from '@/components/skill-activity-tiers'
import { AGENT_LABELS, SkillAgentTabs } from '@/components/skill-agent-tabs'
import { SkillUsageLeaderboard } from '@/components/skill-usage-leaderboard'
import { useAgentUsageTotals, useSkillUsage } from '@/hooks/use-skill-usage'
import { useSkills } from '@/hooks/use-skills'
import { buildSkillEntries, topEntries } from '@/lib/skill-activity'
import { skillDetailPath } from '@/lib/skill-detail-route'
import { summarizeUsage } from '@/lib/skill-usage'
import { REGISTERED_ORIGINS, useSources } from '@/state/sources'

import type { AgentScope } from '@/hooks/use-skill-usage'
import type { Skill } from '@ohmyc/shared'

export function SkillsPage() {
  const navigate = useNavigate()
  const { data: skills, isError: isSkillsError } = useSkills()
  const { data: usage, isError: isUsageError } = useSkillUsage()
  const agentTotals = useAgentUsageTotals()
  const selectedOrigins = useSources(state => state.selected)
  const setSelectedOrigins = useSources(state => state.set)
  // A selection saved across several agents matches no single tab.
  let selectedAgent: AgentScope | null = null
  if (selectedOrigins.size === REGISTERED_ORIGINS.length) {
    selectedAgent = 'all'
  } else if (selectedOrigins.size === 1) {
    selectedAgent = [...selectedOrigins][0]
  }

  const [now] = useState(() => new Date())
  // Recorded usage decides what is shown; the folder scan only enriches matching rows.
  const entries = useMemo(() => buildSkillEntries(skills ?? [], usage ?? [], now), [skills, usage, now])
  const top = useMemo(() => topEntries(entries, 3), [entries])
  const { uses: totalUses, skills: usedSkillCount } = useMemo(() => summarizeUsage(usage ?? []), [usage])
  const openSkill = (skill: Skill) => navigate(skillDetailPath({ id: skill.id, locatorId: skill.locatorId }))

  if (isSkillsError || isUsageError) {
    return <div className="py-16 text-center text-[var(--text-tertiary)]">Failed to load skill usage.</div>
  }
  if (!skills) {
    return null
  }

  return (
    <div>
      <header className="mb-6">
        <h1 className="deco-title-shadow font-display text-[31px] leading-[1.15] font-[510] tracking-[-0.02em] text-[var(--text-primary)]">Skills</h1>
        <p className="mt-2 max-w-2xl text-[14px] leading-[1.65] text-[var(--text-tertiary)] text-pretty">
          Your most-used skills from recorded sessions, then every skill grouped by when you last used it. Move across a trend to inspect its twelve-week history.
        </p>
      </header>

      <SkillAgentTabs
        value={selectedAgent}
        totals={agentTotals}
        onChange={scope => setSelectedOrigins(scope === 'all' ? [...REGISTERED_ORIGINS] : [scope])}
      />

      {entries.length === 0
        ? (
        <div className="grid gap-2 rounded-lg border border-[var(--border-standard)] px-6 py-14 text-center">
          <h2 className="text-[16px] font-[510] text-[var(--text-primary)]">No skills found</h2>
          <span className="text-[13px] text-[var(--text-tertiary)]">Install a skill or enable another local source to see it here.</span>
        </div>
          )
        : (
        <>
          {top.length > 0
            ? <SkillUsageLeaderboard entries={top} totalUses={totalUses} skillCount={usedSkillCount} onOpen={openSkill} />
            : (
                <p className="rounded-lg border border-[var(--border-standard)] px-6 py-8 text-center text-[13px] text-[var(--text-tertiary)]">
                  No recorded skill uses{selectedAgent && selectedAgent !== 'all' ? ` in ${AGENT_LABELS[selectedAgent]} sessions` : ''} yet.
                </p>
              )}
          <SkillActivityTiers
            entries={entries}
            agentLabel={selectedAgent && selectedAgent !== 'all' ? AGENT_LABELS[selectedAgent] : null}
            onOpen={openSkill}
          />
        </>
          )}
    </div>
  )
}
