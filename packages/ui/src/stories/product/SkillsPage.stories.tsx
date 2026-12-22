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

import type { Origin } from '@ohmyc/shared'
import type { Meta, StoryObj } from '@storybook/react-vite'

// `last` is weeks since last use, so the fixture fills every activity tier; `scanned: false` is a skill
// sessions used that no scanned folder holds (committed in another repo), so it has no detail page.
const FIXTURES = [
  { name: 'brainstorming', uses: 142, last: 0, weekly: [6, 9, 4, 12, 15, 11, 18, 14, 10, 16, 13, 14], description: 'Use before any creative work — creating features, building components, or modifying behavior. Explores intent, requirements and design before implementation.' },
  { name: 'systematic-debugging', uses: 87, last: 0, weekly: [2, 5, 8, 3, 9, 12, 6, 4, 11, 7, 9, 11], description: 'Use when encountering any bug, test failure, or unexpected behavior, before proposing fixes.' },
  { name: 'aiden-team-kit-fix-ci', uses: 50, last: 0, weekly: [0, 2, 3, 5, 4, 6, 3, 7, 5, 6, 4, 5], scanned: false },
  { name: 'writing-plans', uses: 41, last: 0, weekly: [0, 0, 3, 1, 0, 6, 2, 8, 4, 7, 5, 5], description: 'Use when you have a spec or requirements for a multi-step task, before touching code.' },
  { name: 'qa', uses: 38, last: 1, weekly: [1, 2, 0, 4, 3, 2, 5, 1, 3, 4, 2, 0], description: 'Test a web page with a real browser and report bugs.' },
  { name: 'changeset', uses: 31, last: 5, weekly: [0, 1, 2, 1, 3, 2, 1, 0, 0, 0, 0, 0], description: 'Add a Changesets release note before opening a pull request.' },
  { name: 'docs-code', uses: 29, last: 8, weekly: [2, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0], description: 'Add, modify, or delete code comments.' },
  { name: 'mockup', uses: 24, last: 16, weekly: [], description: 'Wrap screenshots in device frames.' },
  { name: 'retro', uses: 20, last: 30, weekly: [], description: 'Weekly engineering retrospective.' },
  { name: 'agents-sdk', uses: 0, last: 0, weekly: [], description: 'Build, debug, or review Cloudflare Agents SDK applications using the agents package.' },
]
const WEEK = 7 * 86_400_000

function weeklyPoints(counts: number[]) {
  // Reuse the page's own 12-week window so fixture weeks always line up with "now".
  const weeks = buildUsageSeries([{ week: 'fixture', uses: 0 }], new Date())
  return weeks.map((point, index) => ({ week: point.week, uses: counts[index] })).filter(point => point.uses > 0)
}

// Where each scanned fixture came from, so the Source column shows every kind.
const SOURCES: Record<string, Record<string, unknown>> = {
  brainstorming: { pluginId: 'superpowers@openai-curated', source: 'plugin' },
  'systematic-debugging': { pluginId: 'superpowers@openai-curated', source: 'plugin' },
  'writing-plans': { realDir: '/Users/me/Projects/oss/ohmyc/.agents/skills', source: 'project', scope: 'project' },
  qa: { realDir: '~/gstack/.agents/skills', linked: true },
  changeset: { installSource: 'git@github.com:neo-hack/supermario.git', realDir: '~/.agents/skills' },
  'docs-code': { installSource: 'git@github.com:neo-hack/supermario.git', realDir: '~/.agents/skills' },
  mockup: { installSource: 'emilkowalski/skills', realDir: '~/.agents/skills' },
  retro: { realDir: '~/.codex/skills' },
  'agents-sdk': { installSource: 'cloudflare/skills', realDir: '~/.agents/skills' },
}

// Each agent's slice of the all-agent fixture, so the Agent tabs show distinct totals.
const AGENT_SHARE: Record<string, number> = { claude: 0.62, codex: 0.31, opencode: 0.07 }

function originsOf(args: unknown): Origin[] | null {
  const origins = (args as { origins?: string } | undefined)?.origins
  return origins ? origins.split(',') as Origin[] : null
}

function installSkillHandlers() {
  setMockHandler('skills.list', async args => ({
    skills: FIXTURES.filter(item => item.scanned !== false).map(item => ({
      id: item.name,
      locatorId: `local:${item.name}`,
      frontmatter: { name: item.name, description: item.description ?? '' },
      content: 'x'.repeat(6000),
      raw: '',
      filename: `${item.name}/SKILL.md`,
      dirName: item.name,
      source: 'local' as const,
      scope: 'global' as const,
      origins: (item.name.startsWith('s') ? ['claude'] : ['codex', 'opencode']) as Origin[],
      badges: [],
      sourceProvider: 'claude' as const,
      sourceKind: 'global' as const,
      ...SOURCES[item.name],
    })).filter(skill => originsOf(args)?.some(origin => skill.origins.includes(origin)) ?? true),
  }))
  setMockHandler('timeline.skill_usage', async (args) => {
    const origins = originsOf(args)
    const share = origins ? origins.reduce((sum, origin) => sum + (AGENT_SHARE[origin] ?? 0), 0) : 1
    return {
      data: FIXTURES
        .map(item => ({
          name: item.name,
          uses: Math.round(item.uses * share),
          weekly: weeklyPoints(item.weekly.map(count => Math.round(count * share))),
          lastUsedAt: Date.now() - item.last * WEEK,
        }))
        .filter(item => item.uses > 0),
    }
  })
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
    const leaderboard = canvas.getByRole('region', { name: 'Most used · all time' })
    const rows = within(leaderboard).getAllByRole('button', { name: /^Open / })
    expect(rows.map(row => row.getAttribute('aria-label'))).toEqual(['Open brainstorming', 'Open systematic-debugging'])
    // Recorded usage ranks a skill no scanned folder holds; it reads as a Project source instead of linking.
    expect(within(leaderboard).getByRole('group', { name: 'aiden-team-kit-fix-ci' })).toHaveAccessibleDescription(/\. Project$/)
    expect(canvas.queryByText(/Not in scanned folders/)).not.toBeInTheDocument()
    await canvas.findByText('462 recorded uses across 9 skills')
    // The All agents tab reads the same cached query as the leaderboard.
    expect(canvas.getByRole('radio', { name: 'All agents' })).toBeChecked()
    expect(canvas.getByRole('radio', { name: 'All agents' })).toHaveAccessibleDescription('462 uses, 9 skills')
    expect(canvas.getByRole('img', { name: /^Share of 462 recorded uses: brainstorming 31%/ })).toBeInTheDocument()
    expect(canvas.getByText('Top 3 cover')).toHaveTextContent('Top 3 cover 60%')
    const library = canvas.getByRole('region', { name: 'All skills · 10' })
    expect(library).toHaveTextContent('5 active · 2 fading · 2 dormant · 1 never used')
    expect(within(library).getByRole('region', { name: 'Never used 1' })).toHaveTextContent('agents-sdk')
    expect(within(library).getByRole('button', { name: 'Open mockup' })).toHaveTextContent('emilkowalski/skills')
  },
}
