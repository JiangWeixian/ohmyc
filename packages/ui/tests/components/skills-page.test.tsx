import {
  fireEvent,
  render,
  screen,
  within,
} from '@testing-library/react'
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
const mockState = vi.hoisted(() => ({ skills: [] as unknown[], usage: [] as unknown[] }))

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
const usage = [
  { name: 's1', uses: 41, weekly: [] },
  { name: 's2', uses: 55, weekly: [] },
  { name: 's3', uses: 52, weekly: [] },
  { name: 's4', uses: 49, weekly: [] },
]

// Importing @lobehub/icons breaks jsdom's selector engine (nwsapi) on bracketed Tailwind classes such as `mt-[26px]`.
vi.mock('@/components/agent-glyph', () => ({ AgentGlyph: () => null }))
vi.mock('@/hooks/use-skills', () => ({
  useSkills: () => ({ data: mockState.skills, isError: false }),
  useSkill: () => ({ data: null }),
}))
vi.mock('@/hooks/use-skill-usage', () => ({
  useSkillUsage: () => ({ data: mockState.usage, isError: false }),
}))

beforeEach(() => {
  navigate.mockReset()
  mockState.skills = skills
  mockState.usage = usage
})

afterEach(() => {
  useSources.getState().set(['codex', 'claude', 'opencode'])
  vi.useRealTimers()
})

describe('SkillsPage', () => {
  it('ranks the three most-used skills in leaderboard rows with share and use counts', () => {
    const { container } = render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const leaderboard = screen.getByRole('region', { name: 'Most used · all time' })
    const rows = within(leaderboard).getAllByRole('button', { name: /Open s/ })
    expect(rows).toHaveLength(3)
    expect(rows.map(row => row.getAttribute('aria-label'))).toEqual(['Open s2', 'Open s3', 'Open s4'])
    expect(rows[0]).toHaveAccessibleDescription('Rank 1, 55 uses, 28% of all recorded uses')
    expect(rows[2]).toHaveAccessibleDescription('Rank 3, 49 uses, 25% of all recorded uses')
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
    mockState.usage = [{ name: 's1', uses: 3, weekly: [{ week: '2026-W48', uses: 3 }] }]
    mockState.skills = [skills[0]]
    const { container } = render(<MemoryRouter><SkillsPage /></MemoryRouter>)
    const sparkline = container.querySelector<HTMLElement>('[data-usage-sparkline]')!
    sparkline.getBoundingClientRect = () => ({ left: 0, width: 148 }) as DOMRect

    fireEvent.pointerMove(sparkline, { clientX: 148 })
    expect(within(screen.getByRole('region', { name: 'Most used · all time' })).getByText('3 uses · 2026-W48')).toBeInTheDocument()
  })

  it('lists every skill below the leaderboard as a usage card that opens its detail route', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const library = screen.getByRole('region', { name: 'All skills · 4' })
    const cards = within(library).getAllByRole('button', { name: /Open s/ })
    expect(cards.map(card => card.getAttribute('aria-label'))).toEqual(['Open s1', 'Open s2', 'Open s3', 'Open s4'])
    expect(within(library).getAllByText('Usage')).toHaveLength(4)
    expect(within(cards[0]).getByLabelText('codex')).toBeInTheDocument()
    expect(within(cards[0]).getByLabelText('opencode')).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: 'Skill pages' })).not.toBeInTheDocument()
    fireEvent.click(cards[0])
    expect(navigate).toHaveBeenCalledWith('/explore/skills/s1?locatorId=loc-1')
  })

  it('paginates the library at 50 skills per page through ?page=', () => {
    mockState.skills = Array.from({ length: 51 }, (_, index) => ({ ...skills[0], id: `p${index + 1}`, locatorId: `loc-p${index + 1}`, frontmatter: { name: `p${index + 1}` } }))
    mockState.usage = []
    const { unmount } = render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const pages = screen.getByRole('navigation', { name: 'Skill pages' })
    expect(pages).toHaveTextContent('Page 1 of 2 · 51 skills')
    expect(within(pages).getByRole('link', { name: 'Next' })).toHaveAttribute('href', '/?page=2')
    expect(within(screen.getByRole('region', { name: 'All skills · 51' })).getAllByText('Usage')).toHaveLength(50)
    unmount()

    render(<MemoryRouter initialEntries={['/explore/skills?page=2']}><SkillsPage /></MemoryRouter>)
    const library = screen.getByRole('region', { name: 'All skills · 51' })
    expect(within(library).getByRole('button', { name: 'Open p51' })).toBeInTheDocument()
    expect(within(library).getAllByText('Usage')).toHaveLength(1)
    expect(screen.getByRole('navigation', { name: 'Skill pages' })).toHaveTextContent('Page 2 of 2 · 51 skills')
  })

  it('renders HTML-like descriptions as text and opens the detail route', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getAllByText('<b>required</b>')).toHaveLength(2)
    expect(document.querySelector('b')).toBeNull()
    fireEvent.click(screen.getAllByRole('button', { name: 'Open s2' })[0])
    expect(navigate).toHaveBeenCalledWith('/explore/skills/s2?locatorId=loc-2')
  })

  it('shows no recorded activity when a skill has no usage rows', () => {
    mockState.skills = [skills[0]]
    mockState.usage = []
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    // Once in the leaderboard trend column, once on the library card's chart.
    expect(screen.getAllByText('No recorded activity')).toHaveLength(2)
    expect(screen.queryByText('recorded uses')).not.toBeInTheDocument()
    expect(screen.queryByRole('img', { name: /Share of/ })).not.toBeInTheDocument()
  })

  it('shows an empty state when no skills are available', () => {
    mockState.skills = []
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getByText('No skills found')).toBeInTheDocument()
  })

  it('changes the selected agent through the Agent filter', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const select = screen.getByLabelText('Agent')
    expect(select).toHaveValue('all')
    fireEvent.change(select, { target: { value: 'claude' } })
    expect(select).toHaveValue('claude')
    expect(useSources.getState().selected).toEqual(new Set(['claude']))
  })
})
