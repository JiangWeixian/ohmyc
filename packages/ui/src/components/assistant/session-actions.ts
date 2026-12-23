import type { AssistantSession } from '@/hooks/use-assistant'
import type { QueueNotice } from './format'

export interface SessionActions {
  notice: QueueNotice | null
  nowMs: number
  onOpen: (session: AssistantSession) => void
  onMarkViewed: (session: AssistantSession) => void
}

export function hasShortcutModifier(event: React.KeyboardEvent) {
  return event.ctrlKey || event.altKey || event.metaKey
}

export function isMarkViewedKey(event: React.KeyboardEvent) {
  return (event.key === 'm' || event.key === 'M') && !hasShortcutModifier(event)
}
