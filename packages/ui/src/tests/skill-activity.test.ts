import {
  describe,
  expect,
  it,
} from 'vitest'

import {
  buildSkillEntries,
  changeLabel,
  entryDescription,
  lastUsedLabel,
  repoLabel,
  skillSource,
  sourceTitle,
  topEntries,
  usageForSkill,
} from '@/lib/skill-activity'

import type { SkillUsage } from '@/lib/skill-usage'
import type { Skill } from '@ohmyc/shared'

// Thursday of ISO week 2026-W48.
const NOW = new Date('2026-11-26T12:00:00Z')
const WEEK = 7 * 86_400_000

function skill(id: string, extra: Partial<Skill> = {}): Skill {
  return { id, locatorId: `loc-${id}`, frontmatter: { name: id, description: `${id} description` }, content: 'x'.repeat(400), raw: '', filename: `${id}.md`, source: 'local', ...extra } as Skill
}

function usage(name: string, uses: number, weeksAgo: number): SkillUsage {
  return { name, uses, weekly: [], lastUsedAt: NOW.getTime() - weeksAgo * WEEK }
}

describe('buildSkillEntries', () => {
  it('sorts recorded skills into tiers by weeks since last use, and unused scanned skills into never', () => {
    const entries = buildSkillEntries(
      [skill('a'), skill('b'), skill('c'), skill('d'), skill('e')],
      [usage('a', 9, 0), usage('b', 4, 3), usage('c', 2, 4), usage('d', 1, 12)],
      NOW,
    )
    const tierOf = Object.fromEntries(entries.map(entry => [entry.name, entry.tier]))

    expect(tierOf).toEqual({ a: 'active', b: 'active', c: 'fading', d: 'dormant', e: 'never' })
    expect(entries.find(entry => entry.name === 'c')?.weeksSinceUse).toBe(4)
    expect(entries.find(entry => entry.name === 'e')?.weeksSinceUse).toBeNull()
  })

  it('keeps a recorded name the scan did not find as a project source', () => {
    const [entry] = buildSkillEntries([], [usage('aiden-team-kit-fix-ci', 50, 1)], NOW)

    expect(entry.skill).toBeUndefined()
    expect(entry.tier).toBe('active')
    expect(entryDescription(entry)).toBeNull()
    expect(skillSource(entry)).toEqual({ kind: 'session', label: 'Project' })
  })

  it('matches a plugin skill recorded as plugin:id and sums every name it was recorded under', () => {
    const plugin = skill('brainstorming', { pluginId: 'superpowers@openai-curated', source: 'plugin' })
    const recorded = [
      { ...usage('superpowers:brainstorming', 30, 2), weekly: [{ week: '2026-W46', uses: 30 }] },
      { ...usage('brainstorming', 5, 0), weekly: [{ week: '2026-W46', uses: 2 }, { week: '2026-W48', uses: 3 }] },
    ]
    const entries = buildSkillEntries([plugin], recorded, NOW)

    expect(entries).toHaveLength(1)
    expect(entries[0].skill).toBe(plugin)
    expect(entries[0].usage).toMatchObject({ uses: 35, lastUsedAt: recorded[1].lastUsedAt, weekly: [{ week: '2026-W46', uses: 32 }, { week: '2026-W48', uses: 3 }] })
    expect(usageForSkill(plugin, recorded)?.uses).toBe(35)
  })

  it('collapses duplicate installs of one name into a single entry', () => {
    const local = skill('qa')
    const copy = skill('qa', { locatorId: 'loc-qa-plugin', pluginId: 'gstack@market', source: 'plugin' })
    expect(buildSkillEntries([local, copy], [usage('qa', 3, 0)], NOW)).toHaveLength(1)
    expect(buildSkillEntries([local, copy], [], NOW)).toHaveLength(1)
  })

  it('compares the last four weeks with the four before them', () => {
    const recorded = { ...usage('a', 10, 0), weekly: [{ week: '2026-W42', uses: 4 }, { week: '2026-W47', uses: 5 }, { week: '2026-W48', uses: 1 }] }
    const [entry] = buildSkillEntries([skill('a')], [recorded], NOW)

    expect(entry.trend).toHaveLength(12)
    expect([entry.last4, entry.prev4]).toEqual([6, 4])
  })
})

function sourceOf(extra: Partial<Skill>) {
  return skillSource(buildSkillEntries([skill('x', extra)], [], NOW)[0])
}

describe('skillSource', () => {
  it('keeps plugin and explicitly global sources', () => {
    expect(sourceOf({ pluginId: 'superpowers@openai-curated', installSource: 'ignored/repo', realDir: '~/.codex/plugins' })).toEqual({ kind: 'plugin', label: 'superpowers' })
    expect(sourceOf({ installSource: 'git@github.com:neo-hack/supermario.git', realDir: '~/.agents/skills', scope: 'global' })).toEqual({ kind: 'npx', label: 'neo-hack/supermario' })
    expect(sourceOf({ realDir: '~/gstack/.agents/skills', linked: true, sourceKind: 'global' })).toEqual({ kind: 'linked', label: '~/gstack' })
    expect(sourceOf({ realDir: '~/.agents/skills', sourceKind: 'shared' })).toEqual({ kind: 'local', label: '~/.agents/skills' })
    // A global skill whose folder couldn't be resolved has no source to name.
    expect(sourceOf({ scope: 'global' })).toBeNull()
  })

  it('reads every project, ambiguous, and unmatched source as Project, without the project name', () => {
    expect(sourceOf({ installSource: 'ignored/repo', realDir: '/Users/me/Projects/bugs/mark3/.claude/skills', source: 'project', scope: 'project' })).toEqual({ kind: 'project', label: 'Project' })
    expect(sourceOf({ realDir: '~/Projects/pm/.agents/skills', linked: true })).toEqual({ kind: 'project', label: 'Project' })
    expect(sourceOf({})).toEqual({ kind: 'project', label: 'Project' })
    expect(skillSource(buildSkillEntries([], [usage('gone', 1, 0)], NOW)[0])).toEqual({ kind: 'session', label: 'Project' })
  })

  it('reads lock sources as owner/repo and titles each kind', () => {
    expect(['emilkowalski/skills', 'git@github.com:neo-hack/supermario.git', 'https://github.com/vercel-labs/skills.git'].map(source => repoLabel(source)))
      .toEqual(['emilkowalski/skills', 'neo-hack/supermario', 'vercel-labs/skills'])
    expect(sourceTitle({ kind: 'npx', label: 'emilkowalski/skills' })).toBe('npx skills: emilkowalski/skills')
    expect(sourceTitle({ kind: 'project', label: 'Project' })).toBe('Project')
    expect(sourceTitle({ kind: 'session', label: 'Project' })).toBe('Project')
  })
})

describe('topEntries', () => {
  it('ranks only recorded entries, most used first', () => {
    const entries = buildSkillEntries([skill('a'), skill('b'), skill('never')], [usage('a', 2, 0), usage('b', 7, 0), usage('gone', 5, 20)], NOW)
    expect(topEntries(entries, 3).map(entry => entry.name)).toEqual(['b', 'gone', 'a'])
  })
})

describe('labels', () => {
  it('reads weeks since last use', () => {
    expect([0, 1, 6, 12, 26].map(weeks => lastUsedLabel(weeks))).toEqual(['This week', 'Last week', '6 wk ago', '3 mo ago', '6 mo ago'])
  })

  it('reads four-week change', () => {
    expect([changeLabel(0, 0), changeLabel(3, 0), changeLabel(10, 10), changeLabel(13, 10), changeLabel(5, 10)]).toEqual(['—', 'New', 'Flat', '↑ 30%', '↓ 50%'])
  })
})
