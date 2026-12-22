import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { MemoryRouter } from 'react-router-dom'
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { SkillsPage } from '@/routes/skills-page'
import { useSources } from '@/state/sources'

const navigate = vi.hoisted(() => vi.fn())
const mockState = vi.hoisted(() => ({ skills: [] as unknown[], usage: [] as unknown[], totals: {} as Record<string, unknown> }))

vi.mock('react-router-dom', async (importOriginal) => {
  const actual = await importOriginal<typeof import('react-router-dom')>()
  return { ...actual, useNavigate: () => navigate }
})

const skills = [
  {
    id: 's1', locatorId: 'loc-1', frontmatter: { name: 's1', description: 'first' }, content: '', raw: '', filename: 's1.md', source: 'local' as const, origins: ['codex' as const, 'opencode' as const],
  },
  {
    id: 's2', locatorId: 'loc-2', frontmatter: { name: 's2', description: '<b>required</b>' }, content: '', raw: '', filename: 's2.md', source: 'local' as const,
  },
  {
    id: 's3', locatorId: 'loc-3', frontmatter: { name: 's3', description: 'third' }, content: '', raw: '', filename: 's3.md', source: 'local' as const,
  },
  {
    id: 's4', locatorId: 'loc-4', frontmatter: { name: 's4', description: 'fourth' }, content: '', raw: '', filename: 's4.md', source: 'local' as const,
  },
]
const DAY = 86_400_000
const ago = (days: number) => Date.now() - days * DAY
// s1 and s2 are active, s3 fading (6 weeks), s4 dormant (20 weeks).
const usage = [
  { name: 's1', uses: 41, weekly: [], lastUsedAt: ago(1) },
  { name: 's2', uses: 55, weekly: [], lastUsedAt: ago(2) },
  { name: 's3', uses: 52, weekly: [], lastUsedAt: ago(42) },
  { name: 's4', uses: 49, weekly: [], lastUsedAt: ago(140) },
]
const totals = {
  all: { uses: 197, skills: 4 },
  codex: { uses: 120, skills: 3 },
  claude: { uses: 70, skills: 2 },
  opencode: { uses: 7, skills: 1 },
}

// Importing @lobehub/icons breaks jsdom's selector engine (nwsapi) on bracketed Tailwind classes such as `mt-[26px]`.
vi.mock('@/components/agent-glyph', () => ({ AgentGlyph: () => null }))
vi.mock('@/hooks/use-skills', () => ({
  useSkills: () => ({ data: mockState.skills, isError: false }),
  useSkill: () => ({ data: null }),
}))
vi.mock('@/hooks/use-skill-usage', () => ({
  AGENT_SCOPES: ['all', 'codex', 'claude', 'opencode'],
  useSkillUsage: () => ({ data: mockState.usage, isError: false }),
  useAgentUsageTotals: () => mockState.totals,
}))

beforeEach(() => {
  navigate.mockReset()
  mockState.skills = skills
  mockState.usage = usage
  mockState.totals = totals
})

afterEach(() => {
  // The page is still mounted here and subscribes to the store.
  act(() => useSources.getState().set(['codex', 'claude', 'opencode']))
  vi.useRealTimers()
})

/** A count in the All skills summary line, which carries the tier's tooltip. */
function summaryCount(text: string) {
  return screen.getByText((_, element) => element?.tagName === 'SPAN' && element.textContent === text && element.getAttribute('tabindex') === '0')
}

/** The tooltip text a trigger is described by once it opens. */
async function explanationOf(trigger: HTMLElement) {
  await waitFor(() => expect(trigger).toHaveAttribute('aria-describedby'))
  return document.querySelector(`[id="${trigger.getAttribute('aria-describedby')}"]`)
}

describe('SkillsPage', () => {
  it('ranks the three most-used skills in leaderboard rows with share and use counts', () => {
    const { container } = render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const leaderboard = screen.getByRole('region', { name: 'Most used · all time' })
    const rows = within(leaderboard).getAllByRole('button', { name: /Open s/ })
    expect(rows).toHaveLength(3)
    expect(rows.map(row => row.getAttribute('aria-label'))).toEqual(['Open s2', 'Open s3', 'Open s4'])
    expect(rows[0]).toHaveAccessibleDescription('Rank 1, 55 uses, 28% of all recorded uses. Project')
    expect(rows[2]).toHaveAccessibleDescription('Rank 3, 49 uses, 25% of all recorded uses. Project')
    expect(rows[0]).toHaveTextContent('01')
    expect(rows[0]).toHaveTextContent('55')
    expect(rows[0]).not.toHaveClass('active:scale-[0.98]')
    expect(screen.getByRole('heading', { name: 'Most used · all time' })).toBeInTheDocument()
    expect(screen.getByText('197 recorded uses across 4 skills')).toBeInTheDocument()
    expect(container.querySelectorAll('#skill-leaderboard li')).toHaveLength(3)
  })

  it('shows how much of all recorded usage the top three cover', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const strip = screen.getByRole('img', { name: 'Share of 197 recorded uses: s2 28%, s3 26%, s4 25%, 1 other 21%' })
    expect(strip.children).toHaveLength(4)
    expect(screen.getByText('Top 3 cover')).toHaveTextContent('Top 3 cover 79%')
  })

  it('ranks duplicate installs of one skill name only once', () => {
    mockState.skills = [...skills, { ...skills[1], locatorId: 'loc-2-plugin' }]
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const leaderboard = screen.getByRole('region', { name: 'Most used · all time' })
    const rows = within(leaderboard).getAllByRole('button', { name: /Open s/ })
    expect(rows.map(row => row.getAttribute('aria-label'))).toEqual(['Open s2', 'Open s3', 'Open s4'])
    expect(screen.getByRole('img', { name: /Share of 197 recorded uses/ })).toBeInTheDocument()
  })

  it('shows a weekly readout while a pointer moves across a row trend', () => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date('2026-11-26T12:00:00Z'))
    mockState.usage = [{ name: 's1', uses: 3, weekly: [{ week: '2026-W48', uses: 3 }], lastUsedAt: Date.parse('2026-11-25T12:00:00Z') }]
    mockState.skills = [skills[0]]
    const { container } = render(<MemoryRouter><SkillsPage /></MemoryRouter>)
    const sparkline = container.querySelector<HTMLElement>('[data-usage-sparkline]')!
    sparkline.getBoundingClientRect = () => ({ left: 0, width: 148 }) as DOMRect

    const marker = sparkline.querySelector('[data-scrub-marker]')!
    expect(marker).toHaveClass('opacity-0')

    fireEvent.pointerMove(sparkline, { clientX: 148 })
    const readout = within(screen.getByRole('region', { name: 'Most used · all time' })).getByText('3 uses · 2026-W48')
    expect(readout).toHaveClass('opacity-100')
    expect(marker).toHaveClass('opacity-100')
    expect(marker).toHaveStyle({ transform: 'translateX(145px)' })

    // The readout keeps its value while it fades out instead of emptying and shrinking.
    fireEvent.pointerLeave(sparkline)
    expect(readout).toHaveTextContent('3 uses · 2026-W48')
    expect(readout).toHaveClass('opacity-0')
    expect(marker).toHaveClass('opacity-0')
  })

  it('groups every skill into activity tiers below the leaderboard', () => {
    mockState.skills = [...skills, { ...skills[3], id: 's5', locatorId: 'loc-5', frontmatter: { name: 's5', description: 'fifth' }, content: 'x'.repeat(4000) }]
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const library = screen.getByRole('region', { name: 'All skills · 5' })
    expect(library).toHaveTextContent('2 active · 1 fading · 1 dormant · 1 never used')
    const tier = (name: string) => within(library).getByRole('region', { name })
    expect(within(tier('Active 2')).getAllByRole('button').map(row => row.getAttribute('aria-label'))).toEqual(['Open s2', 'Open s1'])
    expect(within(tier('Fading 1')).getByRole('button', { name: 'Open s3' })).toHaveTextContent('6 wk ago')
    expect(within(tier('Dormant 1')).getByRole('button', { name: 'Open s4' })).toHaveTextContent('5 mo ago · 49')
    expect(tier('Never used 1')).toHaveTextContent('1 installed skill, ≈ 1K tokens of skill text, with no recorded use. Candidates to uninstall.')
    fireEvent.click(within(tier('Never used 1')).getByRole('button', { name: 'Open s5' }))
    expect(navigate).toHaveBeenCalledWith('/explore/skills/s5?locatorId=loc-5')
  })

  it('explains every activity tier from the summary counts, by hover or keyboard focus', async () => {
    const user = userEvent.setup()
    mockState.skills = [...skills, { ...skills[3], id: 's5', locatorId: 'loc-5', frontmatter: { name: 's5', description: 'fifth' } }]
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const cases = [
      ['2 active', 'Used in the last 4 weeks. Sorted by recent 4-week usage, with a comparison against the previous 4 weeks.'],
      ['1 fading', 'Last used 4–11 weeks ago. These skills have not appeared in recent sessions.'],
      ['1 dormant', 'No recorded use for 12 weeks or more. Historical usage is still preserved.'],
      ['1 never used', 'Installed but no agent has a recorded use of it.'],
    ] as const
    for (const [text, explanation] of cases) {
      const count = summaryCount(text)
      await user.hover(count)
      expect(await explanationOf(count)).toHaveTextContent(explanation)
      await user.unhover(count)
    }

    // Headings stay plain text: the rule beside each one already explains it.
    for (const heading of ['Active 2', 'Fading 1', 'Dormant 1', 'Never used 1']) {
      expect(screen.getByRole('heading', { name: heading })).not.toHaveAttribute('tabindex')
    }

    const active = summaryCount('2 active')
    fireEvent.focus(active)
    expect(await explanationOf(active)).toHaveTextContent(cases[0][1])
  })

  it('scopes the Never used explanation to the selected agent', async () => {
    const user = userEvent.setup()
    act(() => useSources.getState().set(['codex']))
    mockState.skills = [...skills, { ...skills[3], id: 's5', locatorId: 'loc-5', frontmatter: { name: 's5', description: 'fifth' } }]
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const never = summaryCount('1 never used')
    await user.hover(never)
    expect(await explanationOf(never)).toHaveTextContent('Installed but no recorded use in Codex sessions. Check other agents before uninstalling.')
  })

  it('keeps a recorded skill the folder scan did not find, without a detail link', () => {
    mockState.usage = [...usage, { name: 'aiden-team-kit-fix-ci', uses: 60, weekly: [], lastUsedAt: ago(3) }]
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const leaderboard = screen.getByRole('region', { name: 'Most used · all time' })
    const row = within(leaderboard).getByRole('group', { name: 'aiden-team-kit-fix-ci' })
    expect(row).toHaveAccessibleDescription('Rank 1, 60 uses, 23% of all recorded uses. Project')
    expect(row.querySelector('[data-skill-source="session"]')).toHaveTextContent('Project')
    expect(row).not.toHaveTextContent('mark3')
    expect(screen.queryByText(/Not in scanned folders/)).not.toBeInTheDocument()
    expect(within(leaderboard).getAllByRole('button').map(button => button.getAttribute('aria-label'))).toEqual(['Open s2', 'Open s3'])
    const active = within(screen.getByRole('region', { name: 'All skills · 5' })).getByRole('region', { name: 'Active 3' })
    expect(active).toHaveTextContent('aiden-team-kit-fix-ci')
    expect(within(active).getAllByRole('button')).toHaveLength(2)
  })

  it('shows each skill\'s source in the Top 3, tier rows, Dormant pills, and Never used rows', () => {
    mockState.skills = [
      { ...skills[0], pluginId: 'superpowers@openai-curated', source: 'plugin' },
      { ...skills[1], installSource: 'git@github.com:neo-hack/supermario.git', realDir: '~/.agents/skills', scope: 'global' as const },
      { ...skills[2], realDir: '~/gstack/.agents/skills', linked: true, scope: 'global' as const },
      { ...skills[3], realDir: '~/.codex/skills', scope: 'global' as const },
      { ...skills[3], id: 's5', locatorId: 'loc-5', frontmatter: { name: 's5' }, realDir: '/Users/me/Projects/mark3/.agents/skills', source: 'project' as const, scope: 'project' as const },
    ]
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const leaderboard = screen.getByRole('region', { name: 'Most used · all time' })
    expect(within(leaderboard).getByRole('button', { name: 'Open s2' })).toHaveAccessibleDescription('Rank 1, 55 uses, 28% of all recorded uses. npx skills: neo-hack/supermario')
    const library = screen.getByRole('region', { name: 'All skills · 5' })
    const active = within(library).getByRole('region', { name: 'Active 2' })
    expect(within(active).getByRole('button', { name: 'Open s1' })).toHaveTextContent('superpowers')
    expect(within(active).getByRole('button', { name: 'Open s2' })).toHaveTextContent('neo-hack/supermario')
    expect(within(library).getByRole('region', { name: 'Fading 1' })).toHaveTextContent('~/gstack')
    expect(within(library).getByRole('button', { name: 'Open s4' })).toHaveTextContent('~/.codex/skills · 5 mo ago · 49')
    expect(within(library).getByRole('button', { name: 'Open s5' })).toHaveTextContent('Project · ≈ 0')
    expect(library).not.toHaveTextContent('mark3')
  })

  it('renders HTML-like descriptions as text and opens the detail route', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getAllByText('<b>required</b>')).toHaveLength(2)
    expect(document.querySelector('b')).toBeNull()
    fireEvent.click(screen.getAllByRole('button', { name: 'Open s2' })[0])
    expect(navigate).toHaveBeenCalledWith('/explore/skills/s2?locatorId=loc-2')
  })

  it('replaces the leaderboard with a note and lists every skill as never used when nothing is recorded', () => {
    mockState.usage = []
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getByText('No recorded skill uses yet.')).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Most used · all time' })).not.toBeInTheDocument()
    expect(screen.queryByRole('img', { name: /Share of/ })).not.toBeInTheDocument()
    expect(within(screen.getByRole('region', { name: 'All skills · 4' })).getByRole('region', { name: 'Never used 4' })).toBeInTheDocument()
  })

  it('shows an empty state when no skills are available, keeping the Agent tabs to switch back', () => {
    mockState.skills = []
    mockState.usage = []
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getByText('No skills found')).toBeInTheDocument()
    expect(screen.getByRole('radiogroup', { name: 'Agent' })).toBeInTheDocument()
  })

  it('shows each agent\'s recorded uses, share, and used-skill count on the Agent tabs', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const tabs = within(screen.getByRole('radiogroup', { name: 'Agent' })).getAllByRole('radio')
    expect(tabs.map(tab => tab.getAttribute('aria-label'))).toEqual(['All agents', 'Codex', 'Claude', 'OpenCode'])
    expect(tabs[0]).toBeChecked()
    expect(tabs[0]).toHaveAccessibleDescription('197 uses, 4 skills')
    expect(tabs[0]).toHaveTextContent('uses · 4 skills')
    expect(tabs[2]).toHaveAccessibleDescription('70 uses, 36% of all uses, 2 skills')
    expect(tabs[2]).toHaveTextContent('36% of uses · 2 skills')
    expect(tabs[3]).toHaveTextContent('7')
  })

  it('shows a dash on a tab whose totals are still loading', () => {
    mockState.totals = { all: totals.all }
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const claude = screen.getByRole('radio', { name: 'Claude' })
    expect(claude).toHaveTextContent('—')
    expect(claude).toHaveAccessibleDescription('Loading usage')
  })

  it('scopes the page to the agent picked on the Agent tabs, by click or arrow key', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const claude = screen.getByRole('radio', { name: 'Claude' })
    fireEvent.click(claude)
    expect(useSources.getState().selected).toEqual(new Set(['claude']))
    expect(claude).toBeChecked()
    expect(claude).toHaveAttribute('tabindex', '0')
    expect(screen.getByRole('radio', { name: 'All agents' })).toHaveAttribute('tabindex', '-1')

    fireEvent.keyDown(claude, { key: 'ArrowRight' })
    expect(useSources.getState().selected).toEqual(new Set(['opencode']))
    expect(screen.getByRole('radio', { name: 'OpenCode' })).toHaveFocus()

    fireEvent.keyDown(screen.getByRole('radio', { name: 'OpenCode' }), { key: 'ArrowRight' })
    expect(useSources.getState().selected).toEqual(new Set(['codex', 'claude', 'opencode']))
    expect(screen.getByRole('radio', { name: 'All agents' })).toHaveFocus()
  })

  it('checks no tab when a saved selection spans several agents', () => {
    useSources.getState().set(['claude', 'codex'])
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.queryByRole('radio', { checked: true })).not.toBeInTheDocument()
    expect(screen.getByRole('radio', { name: 'All agents' })).toHaveAttribute('tabindex', '0')
  })
})
