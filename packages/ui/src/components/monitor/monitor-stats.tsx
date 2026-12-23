import { useMemo } from 'react'

import {
  type EventsResult,
  useTimelineEvents,
  useTimelineStatus,
} from '@/hooks/use-timeline'

interface MonitorStats {
  sessions: number
  tokens: number
  turns: number
}

export function useMonitorStats(): {
  stats: MonitorStats
  isLoading: boolean
  isError: boolean
} {
  const { isLoading: statusLoading, isError: statusError } = useTimelineStatus()
  const { data: events, isLoading: eventsLoading, isError: eventsError } = useTimelineEvents({})

  const stats = useMemo(
    () => deriveMonitorStats(events),
    [events],
  )
  const isLoading = statusLoading || eventsLoading
  const isError = statusError || eventsError

  return {
    stats,
    isLoading,
    isError,
  }
}

function deriveMonitorStats(events?: EventsResult): MonitorStats {
  const days = events?.days ?? []
  const sessions = days.reduce((sum, day) => sum + day.session_count, 0)
  const tokens = days.reduce((sum, day) => sum + day.token_count, 0)
  const turns = days.reduce((sum, day) => sum + day.turn_count, 0)

  return {
    sessions,
    tokens,
    turns,
  }
}

export function formatCompactNumber(value: number): string {
  if (value >= 1_000_000) {
    return `${(value / 1_000_000).toFixed(1)}M`
  }
  if (value >= 1000) {
    return `${(value / 1000).toFixed(1)}k`
  }
  return String(value)
}
