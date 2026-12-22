import type { SkillUsage, SkillUsagePoint } from '@ohmyc/shared'

export type { SkillUsage, SkillUsagePoint } from '@ohmyc/shared'

const DAY_MS = 86_400_000
const WEEK_MS = DAY_MS * 7
const numberFormatter = new Intl.NumberFormat('en-US')

export function startOfUtcMonday(value: Date): Date {
  const date = new Date(Date.UTC(value.getUTCFullYear(), value.getUTCMonth(), value.getUTCDate()))
  date.setUTCDate(date.getUTCDate() - ((date.getUTCDay() + 6) % 7))
  return date
}

function isoWeekKey(value: Date): string {
  const monday = startOfUtcMonday(value)
  const thursday = new Date(monday)
  thursday.setUTCDate(thursday.getUTCDate() + 3)
  const isoYear = thursday.getUTCFullYear()
  const firstMonday = startOfUtcMonday(new Date(Date.UTC(isoYear, 0, 4)))
  const week = Math.round((monday.getTime() - firstMonday.getTime()) / WEEK_MS) + 1
  return `${isoYear}-W${String(week).padStart(2, '0')}`
}

export function buildUsageSeries(weekly: readonly SkillUsagePoint[], now: Date): SkillUsagePoint[] {
  if (weekly.length === 0) {
    return []
  }
  const counts = new Map(weekly.map(point => [point.week, point.uses]))
  const currentMonday = startOfUtcMonday(now)
  return Array.from({ length: 12 }, (_, index) => {
    const date = new Date(currentMonday)
    date.setUTCDate(date.getUTCDate() - (11 - index) * 7)
    const week = isoWeekKey(date)
    return { week, uses: counts.get(week) ?? 0 }
  })
}

function compact(value: number): string {
  const units = ['', 'K', 'M', 'B']
  let unit = 0
  let scaled = value
  while (scaled >= 1000 && unit < units.length - 1) {
    scaled /= 1000
    unit += 1
  }
  const rounded = Math.round(scaled * 10) / 10
  return `${String(rounded).replace(/\.0$/, '')}${units[unit]}`
}

export function estimateTokens(content: string): number {
  return Math.ceil(content.length / 4)
}

export function formatTokenCount(tokens: number): string {
  return `≈ ${compact(tokens)}`
}

export function formatEstimatedTokens(content: string): string {
  return formatTokenCount(estimateTokens(content))
}

interface UsageChartBox {
  width: number
  height: number
  pad: number
}

/** Line/area paths for a weekly usage series inside a padded box; a single point draws as a flat line. */
export function usageGeometry(trend: SkillUsagePoint[], { width, height, pad }: UsageChartBox) {
  const max = Math.max(...trend.map(point => point.uses), 1)
  const yFor = (uses: number) => height - pad - (uses / max) * (height - pad * 2)
  if (trend.length === 1) {
    const point = trend[0]
    const y = yFor(point.uses)
    return {
      points: [{ x: width / 2, y, uses: point.uses }],
      line: `M${pad},${y} L${width - pad},${y}`,
      area: `M${pad},${y} L${width - pad},${y} L${width - pad},${height} L${pad},${height} Z`,
    }
  }
  const step = (width - pad * 2) / (trend.length - 1)
  const points = trend.map((point, index) => ({
    x: pad + index * step,
    y: yFor(point.uses),
    uses: point.uses,
  }))
  const line = points.map((point, index) => `${index ? 'L' : 'M'}${point.x},${point.y}`).join(' ')
  const area = `${line} L${points.at(-1)!.x},${height} L${points[0].x},${height} Z`
  return { points, line, area }
}

export function formatUses(value: number): string {
  return `${numberFormatter.format(value)} ${value === 1 ? 'use' : 'uses'}`
}

/** A share of a total as a whole percent; non-zero shares under 1% read `<1%`. */
export function formatShare(share: number): string {
  return share > 0 && share < 0.01 ? '<1%' : `${Math.round(share * 100)}%`
}

export interface UsageSummary {
  uses: number
  skills: number
}

/** Total recorded uses, and how many skills have at least one. */
export function summarizeUsage(usage: readonly SkillUsage[]): UsageSummary {
  const recorded = usage.filter(item => item.uses > 0)
  return { uses: recorded.reduce((sum, item) => sum + item.uses, 0), skills: recorded.length }
}

/** Accent opacity per usage rank, shared by the Top 3 share strip, its rows, and the Agent tab bars. */
export const RANK_SHADES = [0.92, 0.56, 0.32]
