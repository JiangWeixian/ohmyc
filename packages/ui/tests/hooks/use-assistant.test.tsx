import { QueryClientProvider } from '@tanstack/react-query'
import {
  __emitForTests,
  __listenerCountForTests,
  __resetListenersForTests,
} from '@tauri-apps/api/event'
import {
  act,
  renderHook,
  waitFor,
} from '@testing-library/react'
import {
  afterEach,
  expect,
  it,
} from 'vitest'

import { createTestQueryClient } from '../test/render-with-providers'
import { type AssistantSnapshot, useAssistant } from '@/hooks/use-assistant'
import { __setTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'
import { assistantSnapshot } from '@/stories/fixtures/assistant'

afterEach(() => {
  __resetListenersForTests()
  resetMock()
})

function delayedSnapshot(afterSubscription?: AssistantSnapshot) {
  __setTransportForTests('mock')
  const client = createTestQueryClient()
  let finish!: (snapshot: AssistantSnapshot) => void
  const pending = new Promise<AssistantSnapshot>((resolve) => {
    finish = resolve
  })
  setMockHandler('assistant.snapshot', async () =>
    __listenerCountForTests('assistant:changed') > 0 && afterSubscription ? afterSubscription : pending)
  const { result } = renderHook(useAssistant, {
    wrapper: ({ children }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>,
  })
  return { result, finish }
}

it('keeps a live snapshot when an older request finishes after the first push', async () => {
  const { result, finish } = delayedSnapshot()
  const latest = assistantSnapshot()
  await waitFor(() => expect(__listenerCountForTests('assistant:changed')).toBe(1))
  act(() => __emitForTests('assistant:changed', latest))
  await waitFor(() => expect(result.current.data).toEqual(latest))
  await act(async () => finish({ agents: [] }))
  await waitFor(() => expect(result.current.isFetching).toBe(false))
  expect(result.current.data).toEqual(latest)
})

it('recovers changes missed before subscribing while the first snapshot is still pending', async () => {
  const latest = assistantSnapshot()
  const { result, finish } = delayedSnapshot(latest)
  await waitFor(() => expect(result.current.data).toEqual(latest))
  await act(async () => finish({ agents: [] }))
  expect(result.current.data).toEqual(latest)
})
