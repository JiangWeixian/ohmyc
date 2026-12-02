import { render, screen } from '@testing-library/react'
import {
  MemoryRouter,
  Route,
  Routes,
} from 'react-router-dom'
import {
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { skillDetailPath } from '@/lib/skill-detail-route'
import { SkillDetailPage } from '@/routes/skill-detail-page'

const mockState = vi.hoisted(() => ({
  skill: null as unknown,
  locator: vi.fn(),
}))
const baseSkill = {
  id: 'qa', locatorId: 'loc-1', frontmatter: { name: 'qa', description: 'Quality checks' }, content: 'x'.repeat(9531), raw: '', filename: 'qa.md', source: 'local' as const,
}

vi.mock('@/hooks/use-skills', () => ({
  useSkill: (locator: unknown) => {
    mockState.locator(locator)
    return { data: mockState.skill, isLoading: false, isError: false }
  },
}))
vi.mock('@/hooks/use-skill-usage', () => ({
  useSkillUsage: () => ({ data: [{ name: 'qa', uses: 41, weekly: [{ week: '2026-W47', uses: 41 }] }], isError: false }),
}))
vi.mock('@/components/markdown-renderer', () => ({
  MarkdownRenderer: ({ content }: { content: string }) => <div data-testid="markdown">{content}</div>,
}))

function renderDetail(path = '/explore/skills/qa?locatorId=loc-1') {
  return render(
    <MemoryRouter initialEntries={[path]}>
      <Routes>
        <Route path="/explore/skills/:skillName" element={<SkillDetailPage />} />
      </Routes>
    </MemoryRouter>,
  )
}

beforeEach(() => {
  mockState.skill = baseSkill
  mockState.locator.mockReset()
})

describe('skillDetailPath', () => {
  it('preserves an encoded locator', () => {
    expect(skillDetailPath({ id: 'a/b', locatorId: 'skills:shared/a b' })).toBe('/explore/skills/a%2Fb?locatorId=skills%3Ashared%2Fa%20b')
  })
})

describe('SkillDetailPage', () => {
  it('renders direct-route content and both usage metrics', () => {
    renderDetail()

    expect(mockState.locator).toHaveBeenCalledWith({ name: 'qa', locatorId: 'loc-1' })
    expect(screen.getByRole('heading', { name: 'qa' })).toBeInTheDocument()
    expect(screen.getByText('Quality checks')).toBeInTheDocument()
    expect(screen.getAllByText('41')).toHaveLength(2)
    expect(screen.getByText('Recorded uses')).toBeInTheDocument()
    expect(screen.getByText('≈ 2.4K')).toBeInTheDocument()
    expect(screen.getByText('Estimated tokens')).toBeInTheDocument()
    expect(screen.getByTestId('markdown')).toBeInTheDocument()
    expect(screen.queryByText(/Back to Skills/)).not.toBeInTheDocument()
  })

  it('falls back when description is missing', () => {
    mockState.skill = { ...baseSkill, frontmatter: {} }
    renderDetail()

    expect(screen.getByText('No description provided.')).toBeInTheDocument()
  })

  it('shows an unknown-skill state', () => {
    mockState.skill = null
    renderDetail()

    expect(screen.getByText('Skill not found')).toBeInTheDocument()
  })
})
