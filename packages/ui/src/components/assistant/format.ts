// Pure helpers for the assistant panel. No React.

import type { AssistantSession, AssistantStatus } from '@/hooks/use-assistant'
import type { UsageSnapshot } from '@/hooks/use-quota'

export const STATUS_LABEL: Record<AssistantStatus, string> = {
  needsApproval: 'Needs approval',
  replied: 'Replied',
  failed: 'Failed',
  interrupted: 'Interrupted',
  working: 'Working',
  recent: 'Open',
}

/** `now` / `2m` / `1h` / `3d`. */
export function formatRelative(atMs: number, nowMs: number): string {
  const minutes = Math.max(0, (nowMs - atMs) / 60_000)
  if (minutes < 1) {
    return 'now'
  }
  if (minutes < 60) {
    return `${Math.floor(minutes)}m`
  }
  if (minutes < 1440) {
    return `${Math.floor(minutes / 60)}h`
  }
  return `${Math.floor(minutes / 1440)}d`
}

/**
 * The rail's one number per agent: the highest used% across account-level
 * windows, i.e. how close the agent is to being throttled. Null when
 * unknown — the rail then shows a dashed ring and an em dash, never 0%.
 */
export function railPercent(snapshot: UsageSnapshot | undefined): number | null {
  if (!snapshot) {
    return null
  }
  let max: number | null = null
  for (const window of snapshot.windows) {
    if (window.model != null && snapshot.provider !== 'antigravity') {
      continue
    }
    if (window.usedPercent != null && (max == null || window.usedPercent > max)) {
      max = window.usedPercent
    }
  }
  return max
}

export interface QueueNotice {
  session: AssistantSession
  text: string
}

export function noticeFor(notice: QueueNotice | null, session: AssistantSession) {
  const target = notice?.session
  return target?.agent === session.agent && target.sessionId === session.sessionId && target.unreadTurnId === session.unreadTurnId
    ? notice?.text
    : null
}
