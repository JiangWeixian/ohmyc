import {
  describe,
  expect,
  it,
} from 'vitest'

import {
  dailyCap,
  longDate,
  smoothDaily,
} from '@/lib/menubar-trend'

describe('smoothDaily', () => {
  it('spreads a spike into a symmetric triangular hill that preserves the total', () => {
    const values = [0, 0, 0, 0, 0, 0, 160, 0, 0, 0, 0, 0, 0]
    const trend = smoothDaily(values)

    expect(trend[6]).toBe(40)
    expect(trend[5]).toBe(30)
    expect(trend[7]).toBe(30)
    expect(trend[3]).toBe(10)
    expect(trend[2]).toBe(0)
    expect(trend.reduce((sum, value) => sum + value, 0)).toBe(160)
  })

  it('renormalizes weights at the edges', () => {
    expect(smoothDaily([10, 10, 10])).toEqual([10, 10, 10])
    expect(smoothDaily([12])).toEqual([12])
  })

  it('returns an empty series for empty input', () => {
    expect(smoothDaily([])).toEqual([])
  })
})

describe('dailyCap', () => {
  it('caps at 4 × the 75th-percentile active day when a spike exceeds it', () => {
    // Active days sorted: 1..8, 90 → p75 sits on 7 → cap 28; the 90 spike is above it.
    expect(dailyCap([0, 1, 2, 3, 4, 0, 5, 6, 7, 8, 90])).toBe(28)
  })

  it('returns null when no day exceeds the cap', () => {
    expect(dailyCap([10, 12, 0, 14, 11, 13])).toBeNull()
  })

  it('returns null without active days or with a single active day', () => {
    expect(dailyCap([])).toBeNull()
    expect(dailyCap([0, 0, 0])).toBeNull()
    expect(dailyCap([0, 42, 0])).toBeNull()
  })
})

describe('longDate', () => {
  it('formats ISO dates in UTC', () => {
    expect(longDate('2026-11-29')).toBe('Nov 29, 2026')
  })
})
