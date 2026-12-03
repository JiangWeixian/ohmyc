import { Sparkles } from 'lucide-react'
import { useRef, useState } from 'react'
import { Link, useSearchParams } from 'react-router-dom'

import { AgentGlyph } from './agent-glyph'
import { RenderBadgeView } from './render-badge'
import { SkillUsageChart } from './skill-usage-chart'
import { frontmatterText, readRenderBadges } from '@/lib/frontmatter'
import { buildUsageSeries } from '@/lib/skill-usage'

import type { SkillUsage } from '@/lib/skill-usage'
import type { Skill } from '@ohmyc/shared'

const PAGE_SIZE = 50
const numberFormatter = new Intl.NumberFormat('en-US')

function entryKey(skill: Skill): string {
  return skill.locatorId ?? `${skill.source ?? 'local'}:${skill.scope ?? 'global'}:${skill.pluginId ?? 'none'}:${skill.id}`
}

interface SkillLibraryCardProperties {
  skill: Skill
  usage?: SkillUsage
  now: Date
  onOpen: () => void
}

function SkillLibraryCard({ skill, usage, now, onOpen }: SkillLibraryCardProperties) {
  const name = frontmatterText(skill.frontmatter, 'name') || skill.id
  const description = frontmatterText(skill.frontmatter, 'description') || 'No description provided.'
  const badges = readRenderBadges(skill.badges)

  return (
    <article className="overflow-hidden rounded-lg border border-[var(--border-standard)] bg-[var(--surface-raised)] transition-[border-color_160ms_ease,background-color_160ms_ease,transform_120ms_cubic-bezier(.23,1,.32,1)] pointer-fine:hover:border-[var(--border-hover)] active:scale-[0.98] motion-reduce:transform-none motion-reduce:transition-[border-color_120ms_ease,background-color_120ms_ease]">
      <button
        type="button"
        aria-label={`Open ${name}`}
        onClick={onOpen}
        className="block w-full cursor-pointer px-6 pt-6 pb-5 text-left pointer-fine:hover:bg-white/[0.018]"
      >
        <div className="flex items-start gap-3.5">
          <span className="flex size-10 shrink-0 items-center justify-center rounded-[10px] bg-[var(--text-primary)] text-[var(--bg-marketing)]">
            <Sparkles size={18} />
          </span>
          <div className="min-w-0 flex-1 pt-0.5">
            <div className="truncate font-display text-[15px] font-[590] text-[var(--text-primary)]" title={name}>{name}</div>
            {(skill.origins?.length || badges.length > 0)
              ? (
                  // Same origin glyphs and provider badges as EntityCard.
                  <div className="mt-1 flex flex-wrap items-center gap-1.5">
                    {skill.origins?.map(origin => (
                      <span key={origin} title={origin} aria-label={origin} className="inline-flex size-4 items-center justify-center text-[var(--text-tertiary)]">
                        <AgentGlyph name={origin} size={12} />
                      </span>
                    ))}
                    {badges.map((badge, index) => (
                      <RenderBadgeView key={`${badge.kind}-${badge.label}-${index}`} badge={badge} />
                    ))}
                  </div>
                )
              : null}
          </div>
        </div>
        <p className="mt-4 line-clamp-3 min-h-[62px] text-[13px] leading-[1.58] text-[var(--text-secondary)]">{description}</p>
      </button>
      <SkillUsageChart trend={usage ? buildUsageSeries(usage.weekly, now) : []} uses={usage?.uses ?? 0} />
    </article>
  )
}

interface SkillLibraryProperties {
  skills: readonly Skill[]
  usageByName: ReadonlyMap<string, SkillUsage>
  onOpen: (skill: Skill) => void
}

/** Every local skill as a usage card, 50 per page; the page lives in `?page=` like the design mock. */
export function SkillLibrary({ skills, usageByName, onOpen }: SkillLibraryProperties) {
  const [searchParams] = useSearchParams()
  const [now] = useState(() => new Date())
  const headingRef = useRef<HTMLHeadingElement>(null)
  const pageCount = Math.max(1, Math.ceil(skills.length / PAGE_SIZE))
  const requested = Number.parseInt(searchParams.get('page') ?? '1', 10)
  const page = Math.min(Math.max(Number.isFinite(requested) ? requested : 1, 1), pageCount)
  const visible = skills.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE)
  const scrollToTop = () => headingRef.current?.scrollIntoView({ block: 'start' })

  return (
    <section aria-labelledby="all-skills-heading" className="mt-12">
      <h2 ref={headingRef} id="all-skills-heading" className="mb-4 scroll-mt-6 font-mono text-[11px] font-[510] tracking-[.1em] text-[var(--text-secondary)] uppercase">
        All skills · {numberFormatter.format(skills.length)}
      </h2>
      <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
        {visible.map(skill => (
          <SkillLibraryCard key={entryKey(skill)} skill={skill} usage={usageByName.get(skill.id)} now={now} onOpen={() => onOpen(skill)} />
        ))}
      </div>
      {pageCount > 1 && (
        <nav aria-label="Skill pages" className="mt-[26px] flex items-center justify-center gap-[18px] font-mono text-[11px] text-[var(--text-tertiary)]">
          {page === 1
            ? <span className="text-[var(--text-quaternary)]">Previous</span>
            : <Link to={{ search: `?page=${page - 1}` }} onClick={scrollToTop} className="text-[var(--text-secondary)] hover:text-[var(--text-primary)]">Previous</Link>}
          <span>Page {page} of {pageCount} · {numberFormatter.format(skills.length)} skills</span>
          {page === pageCount
            ? <span className="text-[var(--text-quaternary)]">Next</span>
            : <Link to={{ search: `?page=${page + 1}` }} onClick={scrollToTop} className="text-[var(--text-secondary)] hover:text-[var(--text-primary)]">Next</Link>}
        </nav>
      )}
    </section>
  )
}
