import {
  fireEvent,
  render,
  screen,
} from '@testing-library/react'
import {
  describe,
  expect,
  it,
} from 'vitest'

import { SkillUsageChart } from '@/components/skill-usage-chart'

const trend = [
  { week: '2026-W36', uses: 2 },
  { week: '2026-W37', uses: 1 },
  { week: '2026-W38', uses: 2 },
  { week: '2026-W39', uses: 1 },
  { week: '2026-W40', uses: 0 },
  { week: '2026-W41', uses: 2 },
  { week: '2026-W42', uses: 9 },
  { week: '2026-W43', uses: 2 },
  { week: '2026-W44', uses: 3 },
  { week: '2026-W45', uses: 4 },
  { week: '2026-W46', uses: 1 },
  { week: '2026-W47', uses: 1 },
]

describe('SkillUsageChart', () => {
  it('renders an honest empty state without a slider', () => {
    const { container } = render(<SkillUsageChart trend={[]} uses={0} />)

    // One label on the summary line, never a second centered label beneath it.
    expect(screen.getByText('No recorded activity')).toBeInTheDocument()
    expect(screen.queryByText('recorded uses')).not.toBeInTheDocument()
    expect(container.querySelector('[data-usage-empty] line')).toBeInTheDocument()
    expect(screen.queryByRole('slider')).not.toBeInTheDocument()
  })

  it('renders a single point as a horizontal line without invalid coordinates', () => {
    const { container } = render(<SkillUsageChart trend={[{ week: '2026-W47', uses: 1 }]} uses={1} />)

    const line = container.querySelector('.chart-line')
    expect(line?.getAttribute('d')).not.toContain('NaN')
    expect(line?.getAttribute('d')).toContain('L')
    expect(screen.getByText('recorded use')).toBeInTheDocument()
  })

  it('formats totals and scrubs values with a pointer', () => {
    const { container } = render(<SkillUsageChart trend={trend} uses={1284} />)
    const slider = screen.getByRole('slider')
    slider.getBoundingClientRect = () => ({ left: 0, width: 400 }) as DOMRect

    expect(screen.getByText('1,284')).toBeInTheDocument()
    expect(screen.getByText('recorded uses')).toBeInTheDocument()
    fireEvent.pointerMove(slider, { clientX: 200 })

    expect(screen.getByText('9 uses · 2026-W42')).toBeInTheDocument()
    expect(container.querySelector('.scrub-indicator')).not.toHaveStyle({ display: 'none' })
  })

  it('supports Home, End, and arrow keys', () => {
    render(<SkillUsageChart trend={trend} uses={55} />)
    const slider = screen.getByRole('slider')

    fireEvent.keyDown(slider, { key: 'Home' })
    expect(screen.getByText('2 uses · 2026-W36')).toBeInTheDocument()
    fireEvent.keyDown(slider, { key: 'ArrowRight' })
    expect(screen.getByText('1 use · 2026-W37')).toBeInTheDocument()
    fireEvent.keyDown(slider, { key: 'End' })
    expect(screen.getByText('1 use · 2026-W47')).toBeInTheDocument()
  })
})
