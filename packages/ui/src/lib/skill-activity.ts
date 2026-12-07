// Joins recorded skill usage with the folder scan for the Skills page (DESIGN.md → Library pages).
// Recorded usage decides what is shown; a scanned skill only enriches the row that matches it.

import { buildUsageSeries, startOfUtcMonday } from './skill-usage'

import type { SkillUsage, SkillUsagePoint } from './skill-usage'
import type { Skill } from '@ohmyc/shared'

const WEEK_MS = 7 * 86_400_000
const ACTIVE_WEEKS = 4
const DORMANT_WEEKS = 12
const WEEKS_PER_MONTH = 4.35

export type ActivityTier = 'active' | 'fading' | 'dormant' | 'never'

/** One skill on the Skills page: a recorded name, a scanned skill, or both. */
export interface SkillEntry {
  key: string
  name: string
  /** The scanned skill this entry links to; absent when the name isn't in any scanned folder. */
  skill?: Skill
  /** Absent for installed skills with no recorded use. */
  usage?: SkillUsage
  tier: ActivityTier
  /** Whole weeks since the last recorded use; null when never used. */
  weeksSinceUse: number | null
  /** The last twelve weeks, oldest first. */
  trend: SkillUsagePoint[]
  last4: number
  prev4: number
}

function skillName(skill: Skill): string {
  return (typeof skill.frontmatter.name === 'string' && skill.frontmatter.name) || skill.id
}

/** Plugin name without its marketplace, e.g. `superpowers` from `superpowers@openai-curated`. */
export function pluginName(skill: Skill): string | undefined {
  return skill.pluginId?.split('@')[0]
}

/** Names a session may record for a skill: its id, and `plugin:id` for plugin skills. */
function recordedNames(skill: Skill): string[] {
  const plugin = pluginName(skill)
  return plugin ? [skill.id, `${plugin}:${skill.id}`] : [skill.id]
}

/** Sums two recorded names that resolve to the same skill, e.g. `brainstorming` and `superpowers:brainstorming`. */
function mergeUsage(a: SkillUsage, b: SkillUsage): SkillUsage {
  const weekly = new Map(a.weekly.map(point => [point.week, point.uses]))
  for (const point of b.weekly) {
    weekly.set(point.week, (weekly.get(point.week) ?? 0) + point.uses)
  }
  return {
    name: a.name,
    uses: a.uses + b.uses,
    weekly: [...weekly].map(([week, uses]) => ({ week, uses })).toSorted((x, y) => x.week.localeCompare(y.week)),
    lastUsedAt: Math.max(a.lastUsedAt, b.lastUsedAt),
  }
}

function sum(points: readonly SkillUsagePoint[]): number {
  return points.reduce((total, point) => total + point.uses, 0)
}

function recordedEntry(usage: SkillUsage, skill: Skill | undefined, now: Date): SkillEntry {
  const trend = buildUsageSeries(usage.weekly, now)
  const weeksSinceUse = Math.max(0, Math.round((startOfUtcMonday(now).getTime() - startOfUtcMonday(new Date(usage.lastUsedAt)).getTime()) / WEEK_MS))
  let tier: ActivityTier = 'dormant'
  if (weeksSinceUse < ACTIVE_WEEKS) {
    tier = 'active'
  } else if (weeksSinceUse < DORMANT_WEEKS) {
    tier = 'fading'
  }
  return {
    key: usage.name,
    name: skill ? skillName(skill) : usage.name,
    skill,
    usage,
    tier,
    weeksSinceUse,
    trend,
    last4: sum(trend.slice(8)),
    prev4: sum(trend.slice(4, 8)),
  }
}

/**
 * Every skill once by name. Recorded names come first and keep their counts whether or not the scan
 * found them; scanned skills nobody used follow as `never`. Duplicate installs of a name collapse
 * into one entry because usage is recorded by name.
 */
export function buildSkillEntries(skills: readonly Skill[], usage: readonly SkillUsage[], now: Date): SkillEntry[] {
  const skillByName = new Map<string, Skill>()
  for (const skill of skills) {
    for (const name of recordedNames(skill)) {
      if (!skillByName.has(name)) {
        skillByName.set(name, skill)
      }
    }
  }

  const usageBySkill = new Map<Skill, SkillUsage>()
  const unmatched: SkillUsage[] = []
  for (const item of usage) {
    if (item.uses <= 0) {
      continue
    }
    const skill = skillByName.get(item.name)
    if (!skill) {
      unmatched.push(item)
      continue
    }
    const existing = usageBySkill.get(skill)
    usageBySkill.set(skill, existing ? mergeUsage(existing, item) : item)
  }

  const entries = [
    ...[...usageBySkill].map(([skill, item]) => recordedEntry(item, skill, now)),
    ...unmatched.map(item => recordedEntry(item, undefined, now)),
  ]
  const shownIds = new Set([...usageBySkill.keys()].map(skill => skill.id))
  for (const skill of skills) {
    if (shownIds.has(skill.id)) {
      continue
    }
    shownIds.add(skill.id)
    entries.push({
      key: skill.locatorId ?? skill.id,
      name: skillName(skill),
      skill,
      tier: 'never',
      weeksSinceUse: null,
      trend: [],
      last4: 0,
      prev4: 0,
    })
  }
  return entries
}

/** Recorded usage for one scanned skill, summed over every name it may be recorded under. */
export function usageForSkill(skill: Skill, usage: readonly SkillUsage[]): SkillUsage | undefined {
  const names = new Set(recordedNames(skill))
  let merged: SkillUsage | undefined
  for (const item of usage) {
    if (item.uses > 0 && names.has(item.name)) {
      merged = merged ? mergeUsage(merged, item) : item
    }
  }
  return merged
}

/** The most-used recorded entries, highest first. */
export function topEntries(entries: readonly SkillEntry[], count: number): SkillEntry[] {
  return entries
    .filter(entry => entry.usage)
    .toSorted((a, b) => b.usage!.uses - a.usage!.uses || a.name.localeCompare(b.name))
    .slice(0, count)
}

/** A matched skill's description; null for a recorded name the scan didn't find. */
export function entryDescription(entry: SkillEntry): string | null {
  if (!entry.skill) {
    return null
  }
  const description = entry.skill.frontmatter.description
  return (typeof description === 'string' && description) || 'No description provided.'
}

export type SourceKind = 'plugin' | 'npx' | 'linked' | 'project' | 'local' | 'session'

export interface SkillSource {
  kind: SourceKind
  label: string
}

const SOURCE_KIND_LABELS: Record<SourceKind, string> = {
  plugin: 'Plugin',
  npx: 'npx skills',
  linked: 'Symlinked folder',
  project: 'Project',
  local: 'Local folder',
  session: 'Project',
}

// A skills folder inside a home or repo, dropped so a symlinked checkout reads `~/gstack`.
const SKILL_FOLDER = /\/\.(?:agents|claude|codex|opencode)\/skills?$/

/** `owner/repo` from a lock `source`, which may be a git URL. */
export function repoLabel(source: string): string {
  return source.replace(/\.git$/, '').replace(/^(?:git@[^:]+:|[a-z+]+:\/\/[^/]+\/)/, '')
}

const PROJECT = 'Project'

/**
 * Where a skill came from. Every project-based source reads just `Project`, without the project's name;
 * a recorded name the scan didn't find is one too, kept as its own kind so it can read faded.
 */
export function skillSource(entry: SkillEntry): SkillSource | null {
  const { skill } = entry
  if (!skill) {
    return entry.usage ? { kind: 'session', label: PROJECT } : null
  }
  const plugin = pluginName(skill)
  if (plugin) {
    return { kind: 'plugin', label: plugin }
  }
  const global = skill.scope === 'global' || skill.sourceKind === 'global' || skill.sourceKind === 'shared'
  if (global) {
    if (skill.installSource) {
      return { kind: 'npx', label: repoLabel(skill.installSource) }
    }
    if (skill.realDir) {
      const root = skill.realDir.replace(SKILL_FOLDER, '') || skill.realDir
      return skill.linked ? { kind: 'linked', label: root } : { kind: 'local', label: skill.realDir }
    }
    // The skill's folder couldn't be resolved, so there is no source to name.
    return null
  }
  return { kind: 'project', label: PROJECT }
}

/** Tooltip and screen-reader text naming the kind of source, e.g. `npx skills: emilkowalski/skills`; a project reads `Project`. */
export function sourceTitle(source: SkillSource): string {
  const kind = SOURCE_KIND_LABELS[source.kind]
  return kind === source.label ? kind : `${kind}: ${source.label}`
}

export function lastUsedLabel(weeksSinceUse: number): string {
  if (weeksSinceUse === 0) {
    return 'This week'
  }
  if (weeksSinceUse === 1) {
    return 'Last week'
  }
  if (weeksSinceUse < DORMANT_WEEKS) {
    return `${weeksSinceUse} wk ago`
  }
  return `${Math.round(weeksSinceUse / WEEKS_PER_MONTH)} mo ago`
}

/** Last four weeks against the four before them. */
export function changeLabel(last4: number, prev4: number): string {
  if (prev4 === 0) {
    return last4 === 0 ? '—' : 'New'
  }
  const change = (last4 - prev4) / prev4
  if (Math.abs(change) < 0.1) {
    return 'Flat'
  }
  return `${change > 0 ? '↑' : '↓'} ${Math.round(Math.abs(change) * 100)}%`
}
