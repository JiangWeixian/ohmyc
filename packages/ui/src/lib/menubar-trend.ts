// Shared math for the menubar popover charts (DESIGN.md → Menubar Popover).

const TREND_WEIGHTS = [1, 2, 3, 4, 3, 2, 1]
const CAP_PERCENTILE = 0.75
const CAP_MULTIPLIER = 4
const MONTH_NAMES = [
  'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun',
  'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec',
] as const

/** Centered 7-day triangular-weighted mean; weights renormalize where the window runs off either edge. */
export function smoothDaily(values: readonly number[]): number[] {
  const radius = (TREND_WEIGHTS.length - 1) / 2
  return values.map((_, index) => {
    let sum = 0
    let weight = 0
    for (let offset = -radius; offset <= radius; offset++) {
      const value = values[index + offset]
      if (value !== undefined) {
        sum += value * TREND_WEIGHTS[offset + radius]
        weight += TREND_WEIGHTS[offset + radius]
      }
    }
    return sum / weight
  })
}

/** Column-chart scale cap: 4 × the 75th-percentile active day, or null when no day exceeds it. */
export function dailyCap(values: readonly number[]): number | null {
  const active = values.filter(value => value > 0).toSorted((a, b) => a - b)
  if (active.length === 0) {
    return null
  }
  const position = (active.length - 1) * CAP_PERCENTILE
  const lower = Math.floor(position)
  const upper = Math.ceil(position)
  const cap = (active[lower] + (active[upper] - active[lower]) * (position - lower)) * CAP_MULTIPLIER
  return active.at(-1)! > cap ? cap : null
}

export function longDate(iso: string): string {
  const date = new Date(`${iso}T00:00:00Z`)
  return `${MONTH_NAMES[date.getUTCMonth()]} ${date.getUTCDate()}, ${date.getUTCFullYear()}`
}
