import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { renderHook, waitFor } from '@testing-library/react'
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
} from 'vitest'

import { useSkillUsage } from '@/hooks/use-skill-usage'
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
  useSources.getState().set(['codex', 'claude', 'opencode'])
  resetMock()
  resetTransportForTests()
})

describe('useSkillUsage', () => {
  it('returns the usage array from the timeline response', async () => {
    setMockHandler('timeline.skill_usage', async () => ({
      data: [{ name: 'qa', uses: 1, weekly: [{ week: '2026-W47', uses: 1 }] }],
    }))

    const { result } = renderHook(() => useSkillUsage(), { wrapper: wrapper() })

    await waitFor(() => expect(result.current.isSuccess).toBe(true))
    expect(result.current.data).toEqual([{ name: 'qa', uses: 1, weekly: [{ week: '2026-W47', uses: 1 }] }])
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
})
