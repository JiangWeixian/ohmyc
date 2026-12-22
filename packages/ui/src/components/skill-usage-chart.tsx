import { Activity } from 'lucide-react'
import { useId, useState } from 'react'

import { formatUses, usageGeometry } from '@/lib/skill-usage'
import { cn } from '@/lib/utils'

import type { SkillUsagePoint } from '@/lib/skill-usage'

const numberFormatter = new Intl.NumberFormat('en-US')

interface SkillUsageChartProperties {
  trend: SkillUsagePoint[]
  uses: number
  className?: string
}

const CHART_BOX = { width: 400, height: 110, pad: 7 }

export function SkillUsageChart({ trend, uses, className }: SkillUsageChartProperties) {
  const gradientId = useId()
  const [activeIndex, setActiveIndex] = useState(Math.max(0, trend.length - 1))
  const [active, setActive] = useState(false)
  const hasTrend = trend.length > 0
  const chart = hasTrend ? usageGeometry(trend, CHART_BOX) : null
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
        {hasTrend
          ? (
              <div className="mt-1 font-mono text-[11px] font-[510] text-[var(--text-primary)]">
                {numberFormatter.format(uses)}{' '}
                <span className="font-normal text-[var(--text-quaternary)]">recorded {uses === 1 ? 'use' : 'uses'}</span>
              </div>
            )
          : <div className="mt-1 font-mono text-[11px] text-[var(--text-quaternary)]">No recorded activity</div>}
      </div>

      {hasTrend
        ? (
        <>
          <div
            className="group absolute inset-0 cursor-crosshair touch-pan-y"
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
            <svg className="block size-full overflow-visible" viewBox="0 0 400 110" preserveAspectRatio="none" aria-hidden="true">
              <defs>
                <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0" stopColor="var(--accent-primary)" stopOpacity=".28" />
                  <stop offset=".6" stopColor="var(--accent-primary)" stopOpacity=".1" />
                  <stop offset="1" stopColor="var(--accent-primary)" stopOpacity=".02" />
                </linearGradient>
              </defs>
              {/* Brightens through paint opacity, not element opacity: WebKit moves an element with an opacity animation onto a pixel-snapped layer, which shifted the chart by a pixel for the length of the fade. */}
              <g className="transition-[fill-opacity,stroke-opacity] duration-150 [fill-opacity:0.7] [stroke-opacity:0.7] pointer-fine:group-hover:[fill-opacity:0.95] pointer-fine:group-hover:[stroke-opacity:0.95] group-focus-visible:[fill-opacity:0.95] group-focus-visible:[stroke-opacity:0.95] motion-reduce:transition-none">
                <line x1="0" y1="36" x2="400" y2="36" className="stroke-[var(--border-subtle)] stroke-dasharray-[2_4]" />
                <line x1="0" y1="74" x2="400" y2="74" className="stroke-[var(--border-subtle)] stroke-dasharray-[2_4]" />
                <path d={chart!.area} fill={`url(#${gradientId})`} />
                <path d={chart!.line} className="chart-line fill-none stroke-[var(--accent-primary)] stroke-[1.7]" strokeLinecap="round" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
                <circle cx={chart!.points.at(-1)!.x} cy={chart!.points.at(-1)!.y} r="3" className="fill-[var(--accent-primary)]" />
              </g>
              <g className="scrub-indicator" style={{ display: active ? undefined : 'none' }}>
                <line x1={current!.x} x2={current!.x} y1="3" y2="107" className="stroke-[var(--text-quaternary)]" />
                <circle cx={current!.x} cy={current!.y} r="4" className="fill-[var(--accent-primary)] stroke-[var(--bg-panel)] stroke-[3]" />
              </g>
            </svg>
          </div>
          <div
            className={cn(
              'pointer-events-none absolute top-[13px] right-5 z-10 font-mono text-[10px] text-[var(--text-secondary)] transition-opacity [transition-duration:120ms]',
              active ? 'opacity-100' : 'opacity-0',
            )}
            aria-live="polite"
            aria-hidden={!active}
          >
            {current ? `${formatUses(current.uses)} · ${currentWeek}` : ''}
          </div>
        </>
          )
        : (
        // An honest zero line instead of a second centered label that collides with the summary.
        <svg className="block size-full" viewBox="0 0 400 110" preserveAspectRatio="none" aria-hidden="true" data-usage-empty>
          <line x1={CHART_BOX.pad} x2={CHART_BOX.width - CHART_BOX.pad} y1={CHART_BOX.height - CHART_BOX.pad} y2={CHART_BOX.height - CHART_BOX.pad} strokeDasharray="2 4" vectorEffect="non-scaling-stroke" className="stroke-[var(--text-quaternary)]" />
        </svg>
          )}
    </div>
  )
}
