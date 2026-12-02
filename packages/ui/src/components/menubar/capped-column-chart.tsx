// Menubar column chart — one Recharts bar per day. When a spike would flatten
// ordinary days, the scale caps at 4 × the 75th-percentile active day and
// above-cap columns break past a dashed cap line; only the largest is labeled.

import { useMemo } from 'react'
import {
  Bar,
  BarChart,
  ReferenceLine,
  XAxis,
  YAxis,
} from 'recharts'

import {
  type ChartConfig,
  ChartContainer,
  ChartTooltip,
} from '@/components/chart'
import { formatTokens } from '@/lib/format-tokens'
import { dailyCap, longDate } from '@/lib/menubar-trend'

import type { HeatmapPoint } from '@/hooks/use-timeline'

interface CappedColumnChartProps {
  sessionsUnavailable?: boolean
  tokens: HeatmapPoint[]
  sessions: HeatmapPoint[]
}

interface ColumnRow {
  iso: string
  tokens: number
  display: number
  sessions: number | null
  overCap: boolean
}

const MONO = 'var(--font-mono)'
const OVERSHOOT = 6
const BREAK_TOP = 2
const BREAK_BOTTOM = 3.5
const CAPPED_TOP_MARGIN = 22
const LABEL_EDGE = 16
const LABEL_TEXT = { fontFamily: MONO, fontSize: 9, fontWeight: 500, paintOrder: 'stroke' as const }

interface RechartsTooltipProps {
  active?: boolean
  payload?: Array<{ payload: ColumnRow }>
}

function ColumnTooltipContent({ active, payload }: RechartsTooltipProps) {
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
        {longDate(row.iso)}{row.overCap ? ' · above cap, not to scale' : ''}
      </div>
    </div>
  )
}

interface ColumnShapeProps {
  x?: number
  y?: number
  width?: number
  height?: number
  payload?: ColumnRow
}

function ColumnShape({ x = 0, y = 0, width = 0, height = 0, payload }: ColumnShapeProps) {
  if (!payload) {
    return null
  }
  const baseline = y + height
  if (payload.tokens === 0) {
    return <rect data-column="idle" x={x} y={baseline - 1} width={width} height={1} fill="var(--text-quaternary)" opacity={0.55} />
  }
  if (!payload.overCap) {
    return <rect data-column="day" x={x} y={y} width={width} height={height} fill="var(--menubar-chart-stroke-mid)" opacity={0.5} />
  }
  return (
    <g data-column="over-cap" fill="var(--menubar-chart-peak-color)" style={{ filter: 'var(--menubar-chart-peak-shadow)' }}>
      <rect x={x} y={y - OVERSHOOT} width={width} height={OVERSHOOT + BREAK_TOP} />
      <rect x={x} y={y + BREAK_BOTTOM} width={width} height={Math.max(0, height - BREAK_BOTTOM)} opacity={0.85} />
    </g>
  )
}

interface CapLabelsProps {
  viewBox?: { x?: number; y?: number; width?: number }
  cap: number
  peakIndex: number
  peakTokens: number
  count: number
}

function CapLabels({ viewBox, cap, peakIndex, peakTokens, count }: CapLabelsProps) {
  const { x = 0, y = 0, width = 0 } = viewBox ?? {}
  const peakX = x + ((peakIndex + 0.5) / count) * width
  const capOnRight = peakX < x + width / 2
  return (
    <g data-cap-labels>
      <text
        x={Math.min(Math.max(peakX, x + LABEL_EDGE), x + width - LABEL_EDGE)}
        y={y - OVERSHOOT - 4}
        textAnchor="middle"
        fill="var(--text-secondary)"
        stroke="var(--menubar-popover-bg)"
        strokeWidth={3}
        style={LABEL_TEXT}
      >
        ↑ {formatTokens(peakTokens)}
      </text>
      <text
        x={capOnRight ? x + width - 2 : x + 2}
        y={y - 4}
        textAnchor={capOnRight ? 'end' : 'start'}
        fill="var(--text-quaternary)"
        stroke="var(--menubar-popover-bg)"
        strokeWidth={3}
        style={LABEL_TEXT}
      >
        {formatTokens(cap)} cap
      </text>
    </g>
  )
}

const chartConfig = {
  display: { label: 'Tokens', color: 'hsl(var(--chart-1))' },
} satisfies ChartConfig

export function CappedColumnChart({ tokens, sessions, sessionsUnavailable = false }: CappedColumnChartProps) {
  const { rows, cap, peakIndex } = useMemo(() => {
    const sessionMap = sessionsUnavailable ? null : new Map(sessions.map(p => [p.date, p.value]))
    const cap = dailyCap(tokens.map(p => p.value))
    let peakIndex = 0
    for (const [index, p] of tokens.entries()) {
      if (p.value > tokens[peakIndex].value) {
        peakIndex = index
      }
    }
    const rows = tokens.map<ColumnRow>(p => ({
      iso: p.date,
      tokens: p.value,
      display: cap === null ? p.value : Math.min(p.value, cap),
      sessions: sessionMap ? sessionMap.get(p.date) ?? 0 : null,
      overCap: cap !== null && p.value > cap,
    }))
    return { rows, cap, peakIndex }
  }, [tokens, sessions, sessionsUnavailable])

  return (
    <ChartContainer
      config={chartConfig}
      className="h-[168px] w-full"
      style={{ fontFamily: MONO }}
    >
      <BarChart
        accessibilityLayer
        data={rows}
        barCategoryGap={1}
        margin={{ left: 0, right: 0, top: cap === null ? 8 : CAPPED_TOP_MARGIN, bottom: 0 }}
      >
        <XAxis dataKey="iso" hide />
        <YAxis hide width={0} domain={[0, cap ?? 'dataMax']} allowDataOverflow />
        <ChartTooltip
          cursor={{ fill: 'var(--border-subtle)' }}
          content={<ColumnTooltipContent />}
        />
        <Bar dataKey="display" shape={<ColumnShape />} isAnimationActive={false} />
        {cap === null
          ? null
          : (
              <ReferenceLine
                y={cap}
                stroke="var(--text-quaternary)"
                strokeDasharray="2 3"
                strokeOpacity={0.7}
                label={props => <CapLabels viewBox={props.viewBox} cap={cap} peakIndex={peakIndex} peakTokens={rows[peakIndex].tokens} count={rows.length} />}
              />
            )}
      </BarChart>
    </ChartContainer>
  )
}
