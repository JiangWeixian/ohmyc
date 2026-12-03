import { expect, within } from 'storybook/test'

import { buildUsageSeries } from '@/lib/skill-usage'
import { setMockHandler } from '@/lib/transport/mock'
import { SkillsPage } from '@/routes/skills-page'
import {
  withMockTransport,
  withQueryClient,
  withRouter,
} from '@/stories/decorators/storybook-decorators'
import { ThemeProvider } from '@/theme/theme-provider'

import type { Meta, StoryObj } from '@storybook/react-vite'

const FIXTURES = [
  { name: 'brainstorming', uses: 142, weekly: [6, 9, 4, 12, 15, 11, 18, 14, 10, 16, 13, 14], description: 'Use before any creative work — creating features, building components, or modifying behavior. Explores intent, requirements and design before implementation.' },
  { name: 'systematic-debugging', uses: 87, weekly: [2, 5, 8, 3, 9, 12, 6, 4, 11, 7, 9, 11], description: 'Use when encountering any bug, test failure, or unexpected behavior, before proposing fixes.' },
  { name: 'writing-plans', uses: 41, weekly: [0, 0, 3, 1, 0, 6, 2, 8, 4, 7, 5, 5], description: 'Use when you have a spec or requirements for a multi-step task, before touching code.' },
  { name: 'qa', uses: 38, weekly: [1, 2, 0, 4, 3, 2, 5, 1, 3, 4, 2, 3], description: 'Test a web page with a real browser and report bugs.' },
  { name: 'changeset', uses: 31, weekly: [0, 1, 2, 1, 3, 2, 1, 4, 2, 3, 1, 2], description: 'Add a Changesets release note before opening a pull request.' },
  { name: 'docs-code', uses: 29, weekly: [2, 1, 0, 1, 2, 3, 1, 2, 0, 1, 2, 1], description: 'Add, modify, or delete code comments.' },
  { name: 'mockup', uses: 24, weekly: [0, 0, 1, 0, 2, 1, 0, 1, 3, 0, 1, 2], description: 'Wrap screenshots in device frames.' },
  { name: 'retro', uses: 20, weekly: [1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1], description: 'Weekly engineering retrospective.' },
  { name: 'agents-sdk', uses: 0, weekly: [], description: 'Build, debug, or review Cloudflare Agents SDK applications using the agents package.' },
]

function weeklyPoints(counts: number[]) {
  // Reuse the page's own 12-week window so fixture weeks always line up with "now".
  const weeks = buildUsageSeries([{ week: 'fixture', uses: 0 }], new Date())
  return weeks.map((point, index) => ({ week: point.week, uses: counts[index] })).filter(point => point.uses > 0)
}

function installSkillHandlers() {
  setMockHandler('skills.list', async () => ({
    skills: FIXTURES.map(item => ({
      id: item.name,
      locatorId: `local:${item.name}`,
      frontmatter: { name: item.name, description: item.description },
      content: '',
      raw: '',
      filename: `${item.name}/SKILL.md`,
      dirName: item.name,
      source: 'local',
      scope: 'global',
      origins: item.name.startsWith('s') ? ['claude'] : ['codex', 'opencode'],
      badges: [],
      sourceProvider: 'claude',
      sourceKind: 'global',
    })),
  }))
  setMockHandler('timeline.skill_usage', async () => ({
    data: FIXTURES.filter(item => item.uses > 0).map(item => ({ name: item.name, uses: item.uses, weekly: weeklyPoints(item.weekly) })),
  }))
}

const meta = {
  title: 'Product/SkillsPage',
  component: SkillsPage,
  tags: ['test', 'autodocs'],
  decorators: [
    withQueryClient,
    withRouter(['/explore/skills']),
    Story => <ThemeProvider><div className="min-h-screen bg-[var(--bg-marketing)] p-10"><Story /></div></ThemeProvider>,
    withMockTransport(installSkillHandlers),
  ],
} satisfies Meta<typeof SkillsPage>

export default meta

type Story = StoryObj<typeof meta>

export const Leaderboard: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await canvas.findByRole('heading', { name: 'Most used · all time' })
    const rows = within(canvas.getByRole('region', { name: 'Most used · all time' })).getAllByRole('button', { name: /^Open / })
    expect(rows).toHaveLength(3)
    expect(rows[0]).toHaveAccessibleName('Open brainstorming')
    await canvas.findByText('412 recorded uses across 8 skills')
    expect(canvas.getByRole('img', { name: /^Share of 412 recorded uses: brainstorming 34%/ })).toBeInTheDocument()
    expect(canvas.getByText('Top 3 cover')).toHaveTextContent('Top 3 cover 66%')
    const library = canvas.getByRole('region', { name: 'All skills · 9' })
    expect(within(library).getAllByText('Usage')).toHaveLength(9)
    expect(within(library).getByText('No recorded activity')).toBeInTheDocument()
  },
}
