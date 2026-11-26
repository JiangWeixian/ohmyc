export interface SkillUsagePoint {
  week: string
  uses: number
}

export interface SkillUsage {
  name: string
  uses: number
  weekly: SkillUsagePoint[]
}

const DAY_MS = 86_400_000
const WEEK_MS = DAY_MS * 7
const numberFormatter = new Intl.NumberFormat('en-US')

function startOfUtcMonday(value: Date): Date {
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

export function formatEstimatedTokens(content: string): string {
  return `≈ ${compact(Math.ceil(content.length / 4))}`
}

export function formatUses(value: number): string {
  return `${numberFormatter.format(value)} ${value === 1 ? 'use' : 'uses'}`
}
