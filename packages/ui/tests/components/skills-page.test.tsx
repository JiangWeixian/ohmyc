import {
  fireEvent,
  render,
  screen,
} from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import {
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { SkillsPage } from '@/routes/skills-page'

const navigate = vi.hoisted(() => vi.fn())
const mockState = vi.hoisted(() => ({ skills: [] as unknown[], usage: [] as unknown[] }))

vi.mock('react-router-dom', async (importOriginal) => {
  const actual = await importOriginal<typeof import('react-router-dom')>()
  return { ...actual, useNavigate: () => navigate }
})

const skills = [
  {
    id: 's1', locatorId: 'loc-1', frontmatter: { name: 's1', description: 'first' }, content: '', raw: '', filename: 's1.md', source: 'local' as const,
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

describe('SkillsPage', () => {
  it('shows the three most-used skills with Ghost ranks in one desktop row', () => {
    const { container } = render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    const cards = screen.getAllByRole('button', { name: /Open s/ })
    expect(cards).toHaveLength(3)
    expect(cards.map(card => card.getAttribute('aria-label'))).toEqual(['Open s2', 'Open s3', 'Open s4'])
    expect(screen.getByText('I')).toBeInTheDocument()
    expect(screen.getByText('II')).toBeInTheDocument()
    expect(screen.getByText('III')).toBeInTheDocument()
    expect(container.querySelector('#skill-grid')).toHaveClass('lg:grid-cols-3')
  })

  it('renders HTML-like descriptions as text and opens the detail route', () => {
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getByText('<b>required</b>')).toBeInTheDocument()
    expect(document.querySelector('b')).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Open s2' }))
    expect(navigate).toHaveBeenCalledWith('/explore/skills/s2?locatorId=loc-2')
  })

  it('shows no recorded activity when a skill has no usage rows', () => {
    mockState.skills = [skills[0]]
    mockState.usage = []
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getByText('No recorded activity')).toBeInTheDocument()
  })

  it('shows an empty state when no skills are available', () => {
    mockState.skills = []
    render(<MemoryRouter><SkillsPage /></MemoryRouter>)

    expect(screen.getByText('No skills found')).toBeInTheDocument()
  })
})
