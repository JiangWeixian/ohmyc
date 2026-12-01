import { render } from '@testing-library/react'
import {
  beforeAll,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { CappedColumnChart } from '@/components/menubar/capped-column-chart'

import type { HeatmapPoint } from '@/hooks/use-timeline'

// Recharts sizes itself from getBoundingClientRect, which is 0×0 in jsdom.
beforeAll(() => {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue({
    width: 400,
    height: 200,
    top: 0,
    left: 0,
    bottom: 200,
    right: 400,
    x: 0,
    y: 0,
    toJSON: () => {},
  })
})

function days(values: number[]): HeatmapPoint[] {
  return values.map((value, index) => ({ date: `2026-11-${String(index + 1).padStart(2, '0')}`, value }))
}

describe('CappedColumnChart', () => {
  it('caps a spike, marks it off-scale, and labels the cap', () => {
    const tokens = days([1e6, 2e6, 0, 3e6, 4e6, 5e6, 6e6, 7e6, 8e6, 90e6])
    const { container } = render(<CappedColumnChart tokens={tokens} sessions={[]} />)

    expect(container.querySelectorAll('[data-column]')).toHaveLength(10)
    expect(container.querySelectorAll('[data-column="over-cap"]')).toHaveLength(1)
    expect(container.querySelectorAll('[data-column="idle"]')).toHaveLength(1)
    const labels = container.querySelector('[data-cap-labels]')
    expect(labels).toHaveTextContent('↑ 90M')
    expect(labels).toHaveTextContent('28M cap')
  })

  it('draws a plain linear scale when no day exceeds the cap', () => {
    const { container } = render(<CappedColumnChart tokens={days([10e6, 12e6, 0, 14e6, 11e6])} sessions={[]} />)

    expect(container.querySelectorAll('[data-column="day"]')).toHaveLength(4)
    expect(container.querySelector('[data-column="over-cap"]')).toBeNull()
    expect(container.querySelector('[data-cap-labels]')).toBeNull()
  })

  it('handles empty data without crashing', () => {
    const { container } = render(<CappedColumnChart tokens={[]} sessions={[]} />)
    expect(container.firstChild).toBeInTheDocument()
  })
})
