// React Query hooks for timeline analytics — heatmap, events, years, projects, and sync status.
// Backend transport is selected at build time via packages/ui/src/lib/transport.ts.
import { useQuery } from '@tanstack/react-query'

import { request } from '@/lib/transport'

import type { TimelineMetric } from '@ohmyc/shared'

export type {
  DayEvents,
  EventsResult,
  HeatmapPoint,
  ProjectGroup,
  SessionRow,
  TimelineMetric,
  TimelineStatus,
} from '@ohmyc/shared'

/** Converts an ISO date string (`YYYY-MM-DD`) to UTC midnight milliseconds. */
function isoDateToUtcMs(date: string): number {
  return Date.UTC(
    Number(date.slice(0, 4)),
    Number(date.slice(5, 7)) - 1,
    Number(date.slice(8, 10)),
  )
}

/** Query hook for the list of years that have timeline data. */
export function useTimelineYears() {
  return useQuery({
    queryKey: ['timeline', 'years'],
    queryFn: async () => {
      const r = await request('timeline.years', {})
      return r.years
    },
  })
}

/** Query hook for the list of projects with timeline data. */
export function useTimelineProjects() {
  return useQuery({
    queryKey: ['timeline', 'projects'],
    queryFn: async () => {
      const r = await request('timeline.projects', {})
      return r.projects.filter(project => project.trim().length > 0)
    },
  })
}

/** Query hook for timeline database status (session count and last sync). */
export function useTimelineStatus() {
  return useQuery({
    queryKey: ['timeline', 'status'],
    refetchInterval: 30_000,
    queryFn: () => request('timeline.status', {}),
  })
}

/** Query hook for the yearly heatmap data. */
export function useTimelineHeatmap(params: {
  year: number
  metric: TimelineMetric
  project?: string
}) {
  const { year, metric, project } = params
  const fromMs = isoDateToUtcMs(`${year}-01-01`)
  const toMs = isoDateToUtcMs(`${year}-12-31`)
  return useQuery({
    queryKey: ['timeline', 'heatmap', year, metric, project ?? null],
    refetchInterval: 30_000,
    queryFn: async () => {
      const r = await request('timeline.heatmap', {
        from: fromMs,
        to: toMs,
        metric,
        ...(project ? { project } : {}),
      })
      return r.data
    },
  })
}

/** Date-range variant of {@link useTimelineHeatmap}. */
export function useTimelineHeatmapRange(params: {
  from: string
  to: string
  metric: TimelineMetric
  project?: string
}) {
  const { from, to, metric, project } = params
  const fromMs = isoDateToUtcMs(from)
  const toMs = isoDateToUtcMs(to)
  return useQuery({
    queryKey: ['timeline', 'heatmap-range', from, to, metric, project ?? null],
    refetchInterval: 30_000,
    queryFn: async () => {
      const r = await request('timeline.heatmap', {
        from: fromMs,
        to: toMs,
        metric,
        ...(project ? { project } : {}),
      })
      return r.data
    },
  })
}

/** Query hook for paginated session events grouped by day. */
export function useTimelineEvents(params: { project?: string; year?: number }) {
  const { project, year } = params
  const args: Record<string, unknown> = { limit: 60 }
  if (project) {
    args.project = project
  }
  if (year !== undefined) {
    args.from = isoDateToUtcMs(`${year}-01-01`)
    args.to = isoDateToUtcMs(`${year}-12-31`)
  }
  return useQuery({
    queryKey: ['timeline', 'events', project ?? null, year ?? null],
    queryFn: async () => (await request('timeline.events', args)) ?? { days: [] },
  })
}

/** Independent session counts and tokens with legacy fallback over the calendar range. */
export function useTimelineRangeSummary(from: string, to: string) {
  return useQuery({
    queryKey: ['timeline', 'summary', from, to],
    refetchInterval: 30_000,
    queryFn: () => request('timeline.summary', {
      from: isoDateToUtcMs(from), to: isoDateToUtcMs(to),
    }),
  })
}
