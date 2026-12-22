import { sourceTitle } from '@/lib/skill-activity'
import { cn } from '@/lib/utils'

import type { SkillSource } from '@/lib/skill-activity'

/** A skill's source in mono text; the last-session project of an uninstalled name reads faded. */
export function SkillSourceText({ source, className }: { source: SkillSource | null; className?: string }) {
  if (!source) {
    return <span aria-hidden="true" className={cn('font-mono text-[11px] text-[var(--text-quaternary)]', className)}>—</span>
  }
  return (
    <span
      title={sourceTitle(source)}
      data-skill-source={source.kind}
      className={cn(
        'truncate font-mono text-[11px]',
        source.kind === 'session' ? 'text-[var(--text-quaternary)]' : 'text-[var(--text-secondary)]',
        className,
      )}
    >
      {source.label}
    </span>
  )
}
