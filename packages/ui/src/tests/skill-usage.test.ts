import {
  describe,
  expect,
  it,
} from 'vitest'

import {
  buildUsageSeries,
  formatEstimatedTokens,
  formatUses,
} from '@/lib/skill-usage'

describe('buildUsageSeries', () => {
  it('fills missing weeks with zeroes and preserves recorded counts', () => {
    const series = buildUsageSeries([{ week: '2026-W42', uses: 9 }], new Date('2026-11-26T12:00:00Z'))

    expect(series).toHaveLength(12)
    expect(series[0]).toEqual({ week: '2026-W37', uses: 0 })
    expect(series[5]).toEqual({ week: '2026-W42', uses: 9 })
    expect(series.at(-1)).toEqual({ week: '2026-W48', uses: 0 })
  })

  it('keeps ISO week years correct across New Year', () => {
    const series = buildUsageSeries([{ week: '2025-W52', uses: 2 }], new Date('2026-01-01T12:00:00Z'))

    expect(series).toHaveLength(12)
    expect(series[0]).toEqual({ week: '2025-W42', uses: 0 })
    expect(series[10]).toEqual({ week: '2025-W52', uses: 2 })
    expect(series.at(-1)).toEqual({ week: '2026-W01', uses: 0 })
  })

  it('returns an empty series when no usage was recorded', () => {
    expect(buildUsageSeries([], new Date('2026-11-26T12:00:00Z'))).toEqual([])
  })
})

describe('formatters', () => {
  it('estimates content tokens compactly', () => {
    expect(formatEstimatedTokens('x'.repeat(9531))).toBe('≈ 2.4K')
    expect(formatEstimatedTokens('x'.repeat(4_000_000))).toBe('≈ 1M')
    expect(formatEstimatedTokens('')).toBe('≈ 0')
  })

  it('formats use counts with locale separators and correct pluralization', () => {
    expect(formatUses(1)).toBe('1 use')
    expect(formatUses(1284)).toBe('1,284 uses')
    expect(formatUses(0)).toBe('0 uses')
  })
})
