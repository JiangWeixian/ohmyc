import { useId, useState } from 'react'

import { formatUses, usageGeometry } from '@/lib/skill-usage'
import { cn } from '@/lib/utils'

import type { SkillUsagePoint } from '@/lib/skill-usage'

interface UsageSparklineProperties {
  trend: SkillUsagePoint[]
  width?: number
  height?: number
}

interface Scrub {
  index: number
  visible: boolean
  /** The pointer was already on the chart, so the marker glides; a fresh entry places it directly. */
  glide: boolean
}

/** A pointer-only weekly trend with a readout above it; keyboard users get the full chart on the detail page. */
export function UsageSparkline({ trend, width = 148, height = 30 }: UsageSparklineProperties) {
  const gradientId = useId()
  const [scrub, setScrub] = useState<Scrub | null>(null)
  if (trend.length === 0) {
    return <span className="font-mono text-[10px] text-[var(--text-quaternary)]">No recorded activity</span>
  }
  const chart = usageGeometry(trend, { width, height, pad: 3 })
  // Kept after the pointer leaves, so the readout and marker fade out where they were.
  const point = scrub ? chart.points[scrub.index] : null
  const visible = scrub?.visible ?? false
  const markerClass = cn('transition-[opacity,transform] ease-out motion-reduce:transition-none', visible ? 'opacity-100' : 'opacity-0')
  // Opacity always fades; position glides only between weeks, so a fresh entry places the marker directly.
  const markerDuration = scrub?.glide ? '120ms, 90ms' : '120ms, 0ms'

  return (
    <span
      className="relative block cursor-crosshair touch-pan-y"
      style={{ width, height }}
      data-usage-sparkline
      onPointerMove={(event) => {
        const bounds = event.currentTarget.getBoundingClientRect()
        if (bounds.width <= 0) {
          return
        }
        const ratio = (event.clientX - bounds.left) / bounds.width
        const index = Math.max(0, Math.min(trend.length - 1, Math.round(ratio * (trend.length - 1))))
        setScrub(previous => (previous?.visible && previous.index === index ? previous : { index, visible: true, glide: previous?.visible ?? false }))
      }}
      onPointerLeave={() => setScrub(previous => previous && { ...previous, visible: false, glide: false })}
    >
      {/* A solid chip with a fixed minimum width: it reads as an overlay where it covers the row above, and its edges stay put as the count changes. */}
      <span
        aria-hidden="true"
        className={cn(
          'pointer-events-none absolute right-0 bottom-full z-10 mb-1.5 min-w-[20ch] rounded border border-[var(--border-standard)] bg-[var(--bg-surface)] px-1.5 py-px text-center font-mono text-[10px] whitespace-nowrap text-[var(--text-secondary)] tabular-nums shadow-md transition-opacity [transition-duration:120ms]',
          visible ? 'opacity-100' : 'opacity-0',
        )}
      >
        {scrub ? `${formatUses(trend[scrub.index].uses)} · ${trend[scrub.index].week}` : ''}
      </span>
      <svg
        width={width}
        height={height}
        viewBox={`0 0 ${width} ${height}`}
        className="block overflow-visible"
        aria-hidden="true"
      >
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="var(--accent-primary)" stopOpacity=".28" />
            <stop offset=".6" stopColor="var(--accent-primary)" stopOpacity=".1" />
            <stop offset="1" stopColor="var(--accent-primary)" stopOpacity=".02" />
          </linearGradient>
        </defs>
        {/* Brightens through paint opacity, not element opacity: WebKit moves an element with an opacity animation onto a pixel-snapped layer, which shifted the chart by a pixel for the length of the fade. */}
        <g className="transition-[fill-opacity,stroke-opacity] duration-150 [fill-opacity:0.7] [stroke-opacity:0.7] group-hover:[fill-opacity:0.95] group-hover:[stroke-opacity:0.95] motion-reduce:transition-none">
          <path d={chart.area} fill={`url(#${gradientId})`} />
          <path d={chart.line} className="fill-none stroke-[var(--accent-primary)] stroke-[1.5]" strokeLinecap="round" strokeLinejoin="round" />
          <circle cx={chart.points.at(-1)!.x} cy={chart.points.at(-1)!.y} r="2.5" className="fill-[var(--accent-primary)]" />
        </g>
        {/* Always mounted and moved by transform, so the marker glides between weeks instead of snapping in and out. */}
        <g data-scrub-marker className={markerClass} style={{ transform: `translateX(${point?.x ?? 0}px)`, transitionDuration: markerDuration }}>
          <line x1="0" x2="0" y1="0" y2={height} className="stroke-[var(--text-quaternary)]" />
        </g>
        <circle
          r="3.5"
          className={cn(markerClass, 'fill-[var(--accent-primary)] stroke-[var(--surface-raised)] stroke-[2.5]')}
          style={{ transform: `translate(${point?.x ?? 0}px, ${point?.y ?? 0}px)`, transitionDuration: markerDuration }}
        />
      </svg>
    </span>
  )
}
