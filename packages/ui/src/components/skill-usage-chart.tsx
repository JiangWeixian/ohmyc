import { Activity } from 'lucide-react'
import { useId, useState } from 'react'

import { formatUses } from '@/lib/skill-usage'
import { cn } from '@/lib/utils'

import type { SkillUsagePoint } from '@/lib/skill-usage'

const numberFormatter = new Intl.NumberFormat('en-US')

interface SkillUsageChartProperties {
  trend: SkillUsagePoint[]
  uses: number
  className?: string
}

function geometry(trend: SkillUsagePoint[]) {
  const max = Math.max(...trend.map(point => point.uses), 1)
  const yFor = (uses: number) => 103 - (uses / max) * 96
  if (trend.length === 1) {
    const point = trend[0]
    const y = yFor(point.uses)
    return {
      points: [{ x: 200, y, uses: point.uses }],
      line: `M7,${y} L393,${y}`,
      area: `M7,${y} L393,${y} L393,110 L7,110 Z`,
    }
  }
  const step = 386 / (trend.length - 1)
  const points = trend.map((point, index) => ({
    x: 7 + index * step,
    y: yFor(point.uses),
    uses: point.uses,
  }))
  const line = points.map((point, index) => `${index ? 'L' : 'M'}${point.x},${point.y}`).join(' ')
  const area = `${line} L${points.at(-1)!.x},110 L${points[0].x},110 Z`
  return { points, line, area }
}

export function SkillUsageChart({ trend, uses, className }: SkillUsageChartProperties) {
  const gradientId = useId()
  const [activeIndex, setActiveIndex] = useState(Math.max(0, trend.length - 1))
  const [active, setActive] = useState(false)
  const hasTrend = trend.length > 0
  const chart = hasTrend ? geometry(trend) : null
  const maxUses = Math.max(...trend.map(point => point.uses), 0)
  const resolvedActiveIndex = Math.min(activeIndex, Math.max(0, trend.length - 1))

  const current = hasTrend ? chart!.points[resolvedActiveIndex] : null
  const currentWeek = hasTrend ? trend[resolvedActiveIndex].week : null

  return (
    <div className={cn('relative h-[76px] overflow-hidden', className)}>
      <div className="pointer-events-none absolute top-[13px] left-[22px] z-10">
        <div className="flex items-center gap-1.5 text-[11px] text-[var(--text-tertiary)]">
          <Activity size={11} />
          Usage
        </div>
        <div className="mt-1 font-mono text-[11px] font-[510] text-[var(--text-primary)]">
          {numberFormatter.format(uses)}{' '}
          <span className="font-normal text-[var(--text-quaternary)]">recorded {uses === 1 ? 'use' : 'uses'}</span>
        </div>
      </div>

      {hasTrend
        ? (
        <>
          <div
            className="absolute inset-0 cursor-crosshair touch-pan-y"
            role="slider"
            tabIndex={0}
            aria-label="Weekly skill usage"
            aria-valuemin={0}
            aria-valuemax={maxUses}
            aria-valuenow={current?.uses ?? 0}
            aria-valuetext={current ? `${formatUses(current.uses)} in ${currentWeek}` : 'No recorded activity'}
            onPointerMove={(event) => {
              const bounds = event.currentTarget.getBoundingClientRect()
              if (bounds.width <= 0) {
                return
              }
              const ratio = (event.clientX - bounds.left) / bounds.width
              setActiveIndex(Math.max(0, Math.min(trend.length - 1, Math.round(ratio * (trend.length - 1)))))
              setActive(true)
            }}
            onPointerLeave={() => setActive(false)}
            onFocus={() => setActive(true)}
            onBlur={() => setActive(false)}
            onKeyDown={(event) => {
              if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
                event.preventDefault()
                setActiveIndex(index => Math.max(0, Math.min(trend.length - 1, index + (event.key === 'ArrowRight' ? 1 : -1))))
                setActive(true)
              }
              if (event.key === 'Home') {
                event.preventDefault()
                setActiveIndex(0)
                setActive(true)
              }
              if (event.key === 'End') {
                event.preventDefault()
                setActiveIndex(trend.length - 1)
                setActive(true)
              }
            }}
          >
            <svg className="block size-full overflow-visible opacity-55 transition-opacity duration-150 hover:opacity-85 motion-reduce:transition-none" viewBox="0 0 400 110" preserveAspectRatio="none" aria-hidden="true">
              <defs>
                <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0" stopColor="var(--text-primary)" stopOpacity=".15" />
                  <stop offset="1" stopColor="var(--text-primary)" stopOpacity="0" />
                </linearGradient>
              </defs>
              <line x1="0" y1="36" x2="400" y2="36" className="stroke-[var(--border-subtle)] stroke-dasharray-[2_4]" />
              <line x1="0" y1="74" x2="400" y2="74" className="stroke-[var(--border-subtle)] stroke-dasharray-[2_4]" />
              <path d={chart!.area} fill={`url(#${gradientId})`} />
              <path d={chart!.line} className="chart-line fill-none stroke-[var(--text-primary)] stroke-[1.7]" strokeLinecap="round" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
              <g className="scrub-indicator" style={{ display: active ? undefined : 'none' }}>
                <line x1={current!.x} x2={current!.x} y1="3" y2="107" className="stroke-[var(--text-quaternary)]" />
                <circle cx={current!.x} cy={current!.y} r="4" className="fill-[var(--text-primary)] stroke-[var(--bg-panel)] stroke-[3]" />
              </g>
              <circle cx={chart!.points.at(-1)!.x} cy={chart!.points.at(-1)!.y} r="3" className="fill-[var(--text-primary)]" />
            </svg>
          </div>
          <div className="pointer-events-none absolute top-[13px] right-5 z-10 font-mono text-[10px] text-[var(--text-secondary)]" aria-live="polite">
            {active && current ? `${formatUses(current.uses)} · ${currentWeek}` : ''}
          </div>
        </>
          )
        : (
        <div className="grid h-full place-items-center font-mono text-[10px] text-[var(--text-quaternary)]" role="img" aria-label="No recorded activity">
          No recorded activity
        </div>
          )}
    </div>
  )
}
