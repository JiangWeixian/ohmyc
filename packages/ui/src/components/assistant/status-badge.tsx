// A session's status as a shape plus a label. Each status has its own
// shape, so it never reads by color alone.
import { STATUS_LABEL } from './format'
import { cn } from '@/lib/utils'

import type { AssistantStatus } from '@/hooks/use-assistant'

const SHAPE_COLOR: Record<AssistantStatus, string> = {
  needsApproval: 'var(--accent-signal)',
  replied: 'var(--accent-primary)',
  failed: 'var(--accent-red)',
  interrupted: 'var(--accent-amber)',
  working: 'var(--text-secondary)',
  recent: 'var(--text-quaternary)',
}

function Shape({ status }: { status: AssistantStatus }) {
  switch (status) {
    case 'needsApproval': {
      return <path d="M5 0.5 9.5 5 5 9.5 0.5 5Z" fill="currentColor" />
    }
    case 'replied': {
      return <circle cx="5" cy="5" r="3.5" fill="currentColor" />
    }
    case 'failed': {
      return <path d="M2 2 8 8M8 2 2 8" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    }
    case 'interrupted': {
      return <path d="M3.25 2v6M6.75 2v6" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    }
    case 'working': {
      return <circle cx="5" cy="5" r="3.25" fill="none" stroke="currentColor" strokeWidth="1.5" />
    }
    case 'recent': {
      return <path d="M2.5 5h5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    }
  }
}

export function StatusBadge({ status }: { status: AssistantStatus }) {
  const attention = status === 'needsApproval' || status === 'replied' || status === 'failed' || status === 'interrupted'
  return (
    <span
      data-status={status}
      className={cn(
        'inline-flex items-center gap-1.5 whitespace-nowrap text-[11px]',
        attention ? 'text-[var(--text-secondary)]' : 'text-[var(--text-tertiary)]',
      )}
    >
      <svg
        aria-hidden="true"
        viewBox="0 0 10 10"
        className={cn('size-2.5 shrink-0', status === 'working' && 'motion-safe:animate-pulse')}
        style={{ color: SHAPE_COLOR[status] }}
      >
        <Shape status={status} />
      </svg>
      {STATUS_LABEL[status]}
    </span>
  )
}
