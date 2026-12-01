// Menubar area chart — shadcn ChartContainer wrapping a Recharts AreaChart.
// Plots a 7-day smoothed token trend so idle days and one-off spikes don't
// flatten the shape; tooltips keep the raw day's sessions and tokens.

import { useId, useMemo } from 'react'
import {
  Area,
  AreaChart,
  ReferenceDot,
  XAxis,
  YAxis,
} from 'recharts'

import {
  type ChartConfig,
  ChartContainer,
  ChartTooltip,
} from '@/components/chart'
import { formatTokens } from '@/lib/format-tokens'
import { longDate, smoothDaily } from '@/lib/menubar-trend'

import type { HeatmapPoint } from '@/hooks/use-timeline'

interface AreaTrendChartProps {
  sessionsUnavailable?: boolean
  tokens: HeatmapPoint[]
  sessions: HeatmapPoint[]
}

interface ChartRow {
  iso: string
  tokens: number
  trend: number
  sessions: number | null
}

const MONO = 'var(--font-mono)'

interface RechartsTooltipProps {
  active?: boolean
  payload?: Array<{ payload: ChartRow }>
}

function ChartTooltipContent({ active, payload }: RechartsTooltipProps) {
  if (!active || !payload?.[0]) {
    return null
  }
  const row = payload[0].payload
  return (
    <div
      className="rounded border border-[var(--border-default)] bg-[var(--surface-overlay)] px-2 py-1.5 text-[11px] shadow-md"
      style={{ fontFamily: MONO }}
    >
      <div className="text-[var(--text-primary)]">
        {row.sessions ?? '—'} sessions · {formatTokens(row.tokens)} tokens
      </div>
      <div className="text-[10px] text-[var(--text-tertiary)]">
        {longDate(row.iso)} · trend ≈ {formatTokens(row.trend)}/day
      </div>
    </div>
  )
}

const chartConfig = {
  trend: { label: 'Tokens', color: 'hsl(var(--chart-1))' },
} satisfies ChartConfig

export function AreaTrendChart({ tokens, sessions, sessionsUnavailable = false }: AreaTrendChartProps) {
  const gradientId = useId().replaceAll(':', '')
  const strokeId = `${gradientId}-menubar-area-stroke`
  const fillId = `${gradientId}-menubar-area-fill`
  const chartData = useMemo<ChartRow[]>(() => {
    const sessionMap = sessionsUnavailable ? null : new Map(sessions.map(p => [p.date, p.value]))
    const trend = smoothDaily(tokens.map(p => p.value))
    return tokens.map((p, index) => ({
      iso: p.date,
      tokens: p.value,
      trend: trend[index],
      sessions: sessionMap ? sessionMap.get(p.date) ?? 0 : null,
    }))
  }, [tokens, sessions, sessionsUnavailable])
  const peak = useMemo(() => {
    let best: ChartRow | null = null
    for (const row of chartData) {
      if (!best || row.trend > best.trend) {
        best = row
      }
    }
    return best
  }, [chartData])

  return (
    <ChartContainer
      config={chartConfig}
      className="h-[168px] w-full"
      style={{ fontFamily: MONO }}
    >
      <AreaChart
        accessibilityLayer
        data={chartData}
        margin={{ left: 0, right: 0, top: 8, bottom: 0 }}
      >
        <defs>
          <linearGradient id={strokeId} x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor="var(--menubar-chart-stroke-start)" />
            <stop offset="50%" stopColor="var(--menubar-chart-stroke-mid)" />
            <stop offset="100%" stopColor="var(--menubar-chart-stroke-end)" />
          </linearGradient>
          <linearGradient id={fillId} x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stopColor="var(--menubar-chart-fill-color)" stopOpacity="var(--menubar-chart-fill-opacity)" />
            <stop offset="62%" stopColor="var(--menubar-chart-fill-color)" stopOpacity="0.18" />
            <stop offset="100%" stopColor="var(--menubar-chart-fill-color)" stopOpacity="0.07" />
          </linearGradient>
        </defs>
        {/* Axes stay hidden: the menubar chart should read as a clean sparkline. */}
        <XAxis dataKey="iso" hide />
        <YAxis hide width={0} domain={[0, 'dataMax']} />
        <ChartTooltip
          cursor={{ stroke: 'var(--border-default)' }}
          content={<ChartTooltipContent />}
        />
        <Area
          dataKey="trend"
          type="monotone"
          baseValue={0}
          stroke={`url(#${strokeId})`}
          fill={`url(#${fillId})`}
          fillOpacity={1}
          strokeWidth={1.75}
          dot={false}
          style={{ filter: 'var(--menubar-chart-shadow)' }}
        />
        {peak && peak.trend > 0
          ? (
              <ReferenceDot
                x={peak.iso}
                y={peak.trend}
                r={3}
                fill="var(--menubar-chart-peak-color)"
                stroke="none"
                ifOverflow="extendDomain"
                style={{ filter: 'var(--menubar-chart-peak-shadow)' }}
              />
            )
          : null}
      </AreaChart>
    </ChartContainer>
  )
}
