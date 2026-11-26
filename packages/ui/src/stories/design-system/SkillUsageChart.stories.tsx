import { SkillUsageChart } from '@/components/skill-usage-chart'

import type { Meta, StoryObj } from '@storybook/react-vite'

const meta = {
  title: 'Design System/Skill Usage Chart',
  component: SkillUsageChart,
  tags: ['test', 'autodocs'],
} satisfies Meta<typeof SkillUsageChart>

export default meta

type Story = StoryObj<typeof meta>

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

export const Default: Story = {
  render: () => <div className="w-[420px] bg-[var(--surface-raised)]"><SkillUsageChart trend={trend} uses={55} /></div>,
}

export const SinglePoint: Story = {
  render: () => <div className="w-[420px] bg-[var(--surface-raised)]"><SkillUsageChart trend={[{ week: '2026-W47', uses: 1 }]} uses={1} /></div>,
}

export const Empty: Story = {
  render: () => <div className="w-[420px] bg-[var(--surface-raised)]"><SkillUsageChart trend={[]} uses={0} /></div>,
}

export const LongValue: Story = {
  render: () => <div className="w-[320px] bg-[var(--surface-raised)]"><SkillUsageChart trend={trend.map(point => ({ ...point, uses: point.uses * 128 }))} uses={1284} /></div>,
}
