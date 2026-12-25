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
import {
  ASSISTANT_QUERY_KEY,
  type AssistantSnapshot,
  useAssistant,
} from '@/hooks/use-assistant'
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
  return { result, finish, client }
}

it('keeps a live snapshot when an older request finishes after the first push', async () => {
  const { result, finish, client } = delayedSnapshot()
  const latest = assistantSnapshot()
  await waitFor(() => expect(__listenerCountForTests('assistant:changed')).toBe(1))
  act(() => __emitForTests('assistant:changed', latest))
  await waitFor(() => expect(result.current.data).toEqual(latest))
  await act(async () => finish({ revision: 0, agents: [] }))
  await waitFor(() => expect(client.isFetching({ queryKey: ASSISTANT_QUERY_KEY })).toBe(0))
  expect(client.getQueryData(ASSISTANT_QUERY_KEY)).toEqual(latest)
})

it('recovers changes missed before subscribing while the first snapshot is still pending', async () => {
  const latest = assistantSnapshot()
  const { result, finish } = delayedSnapshot(latest)
  await waitFor(() => expect(result.current.data).toEqual(latest))
  await act(async () => finish({ revision: 0, agents: [] }))
  expect(result.current.data).toEqual(latest)
})

it('keeps a resolved approval cleared when a delayed watcher pushes the older snapshot', async () => {
  const pending = assistantSnapshot()
  pending.agents[0]!.pendingSessions = 1
  const resolved = { revision: pending.revision + 1, agents: [] }
  const { result, finish, client } = delayedSnapshot(pending)
  await waitFor(() => expect(result.current.data).toEqual(pending))
  act(() => __emitForTests('assistant:changed', resolved))
  await waitFor(() => expect(result.current.data).toEqual(resolved))
  await act(async () => {
    __emitForTests('assistant:changed', pending)
    finish(pending)
  })
  expect(client.getQueryData(ASSISTANT_QUERY_KEY)).toEqual(resolved)
})

it('keeps a newer read even when an older push arrives before the response', async () => {
  const { result, finish } = delayedSnapshot()
  await waitFor(() => expect(__listenerCountForTests('assistant:changed')).toBe(1))
  act(() => __emitForTests('assistant:changed', assistantSnapshot()))
  const latest = { revision: 2, agents: [] }
  await act(async () => finish(latest))
  await waitFor(() => expect(result.current.data).toEqual(latest))
})
