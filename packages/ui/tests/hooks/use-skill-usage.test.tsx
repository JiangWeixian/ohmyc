import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  act,
  renderHook,
  waitFor,
} from '@testing-library/react'
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
} from 'vitest'

import { useAgentUsageTotals, useSkillUsage } from '@/hooks/use-skill-usage'
import { __setTransportForTests, resetTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'
import { useSources } from '@/state/sources'

function wrapper() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return ({ children }: { children: React.ReactNode }) => (
    <QueryClientProvider client={client}>{children}</QueryClientProvider>
  )
}

beforeEach(() => {
  __setTransportForTests('mock')
})

afterEach(() => {
  // The hook is still mounted here and subscribes to the store.
  act(() => useSources.getState().set(['codex', 'claude', 'opencode']))
  resetMock()
  resetTransportForTests()
})

describe('useSkillUsage', () => {
  it('returns the usage array from the timeline response', async () => {
    setMockHandler('timeline.skill_usage', async () => ({
      data: [{ name: 'qa', uses: 1, weekly: [{ week: '2026-W47', uses: 1 }], lastUsedAt: 0 }],
    }))

    const { result } = renderHook(() => useSkillUsage(), { wrapper: wrapper() })

    await waitFor(() => expect(result.current.isSuccess).toBe(true))
    expect(result.current.data).toEqual([{ name: 'qa', uses: 1, weekly: [{ week: '2026-W47', uses: 1 }], lastUsedAt: 0 }])
  })

  it('passes the selected agent origins to the usage query', async () => {
    useSources.getState().set(['claude'])
    let received: unknown
    setMockHandler('timeline.skill_usage', async (args) => {
      received = args
      return { data: [] }
    })

    const { result } = renderHook(() => useSkillUsage(), { wrapper: wrapper() })

    await waitFor(() => expect(result.current.isSuccess).toBe(true))
    expect(received).toEqual({ origins: 'claude' })
  })

  it('totals recorded uses for all agents and for each registered agent', async () => {
    const byOrigins: Record<string, import('@ohmyc/shared').SkillUsage[]> = {
      all: [{ name: 'qa', uses: 5, weekly: [], lastUsedAt: 0 }, { name: 'tdd', uses: 2, weekly: [], lastUsedAt: 0 }, { name: 'unused', uses: 0, weekly: [], lastUsedAt: 0 }],
      codex: [{ name: 'qa', uses: 3, weekly: [], lastUsedAt: 0 }],
      claude: [{ name: 'qa', uses: 2, weekly: [], lastUsedAt: 0 }, { name: 'tdd', uses: 2, weekly: [], lastUsedAt: 0 }],
      opencode: [],
    }
    setMockHandler('timeline.skill_usage', async args => ({ data: byOrigins[(args as { origins?: string }).origins ?? 'all'] }))

    const { result } = renderHook(() => useAgentUsageTotals(), { wrapper: wrapper() })

    await waitFor(() => expect(Object.keys(result.current)).toHaveLength(4))
    expect(result.current).toEqual({
      all: { uses: 7, skills: 2 },
      codex: { uses: 3, skills: 1 },
      claude: { uses: 4, skills: 2 },
      opencode: { uses: 0, skills: 0 },
    })
  })
})
