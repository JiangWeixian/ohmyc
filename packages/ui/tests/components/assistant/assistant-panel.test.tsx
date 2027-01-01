import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@testing-library/react'
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { renderWithProviders } from '../../test/render-with-providers'
import { AssistantPanel } from '@/components/assistant/assistant-panel'
import { formatRelative, railPercent } from '@/components/assistant/format'
import { ASSISTANT_QUERY_KEY } from '@/hooks/use-assistant'
import { __setTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'
import { assistantSnapshot } from '@/stories/fixtures/assistant'
import { quotaSnapshots } from '@/stories/fixtures/quota'

import type { AssistantSnapshot, JumpOutcome } from '@/hooks/use-assistant'
import type { AssistantLayout, CommandMap } from '@/ipc'

// Keep jsdom's selector engine away from third-party icon markup.
vi.mock('@/components/settings/provider-glyph', () => ({ ProviderGlyph: () => null }))

interface Calls {
  layouts: Array<{ surface: string; rows: number }>
  drags: number
  opened: CommandMap['assistant.open_session']['args'][]
  viewed: CommandMap['assistant.mark_viewed']['args'][]
}

function nextSnapshot(snapshot: AssistantSnapshot): AssistantSnapshot {
  return { ...structuredClone(snapshot), revision: snapshot.revision + 1 }
}

function install(outcome: JumpOutcome, snapshot: AssistantSnapshot = assistantSnapshot(), mirrored = false): Calls {
  const calls: Calls = { layouts: [], drags: 0, opened: [], viewed: [] }
  setMockHandler('assistant.snapshot', async () => snapshot)
  setMockHandler('quota.list', async () => quotaSnapshots())
  setMockHandler('assistant.set_layout', async ({ surface, rows }) => {
    calls.layouts.push({ surface, rows })
    return { expanded: ['rail', 'panel', 'list'].includes(surface), mirrored, miniTop: surface === 'panel' ? 120 : 0 }
  })
  setMockHandler('assistant.open_session', async (args) => {
    calls.opened.push(args)
    return outcome
  })
  setMockHandler('assistant.mark_viewed', async (args) => {
    calls.viewed.push(args)
    return true
  })
  setMockHandler('assistant.start_drag', async () => {
    calls.drags++
    return null
  })
  return calls
}

const control = (name: RegExp) => screen.findByRole('button', { name })

function delayNextLayout() {
  let finish!: (layout: AssistantLayout) => void
  const pending = new Promise<AssistantLayout>((resolve) => {
    finish = resolve
  })
  const layout = vi.fn(async (): Promise<AssistantLayout> => ({ expanded: true, mirrored: false, miniTop: 0 }))
  setMockHandler('assistant.set_layout', layout.mockReturnValueOnce(pending))
  return (result: AssistantLayout) => act(async () => finish(result))
}

async function agentButton(name: RegExp) {
  if (!screen.queryByRole('navigation', { name: 'Agents' })) {
    fireEvent.click(await control(/^Agent quotas/))
  }
  return control(name)
}

describe('AssistantPanel', () => {
  beforeEach(() => {
    __setTransportForTests('mock')
  })
  afterEach(() => {
    resetMock()
  })

  it('includes pending and unread sessions in the task queue without implicit reads', async () => {
    const snapshot = assistantSnapshot()
    const latest = snapshot.agents[1]!.sessions[1]!
    latest.lastActivityAtMs = Date.now()
    latest.replyPreview = 'Updated the four corner marks.'
    const calls = install({ outcome: 'confirmed' }, snapshot)
    renderWithProviders(<AssistantPanel />)

    expect(await control(/Show 4 unread replies/)).toHaveTextContent('Updated the four corner marks.')
    expect(await control(/Unread replies, 4/)).toHaveTextContent('4')
    expect(await control(/OhMyC panel/)).toHaveAttribute('data-working', 'true')
    expect(await control(/Agent quotas, 1 waiting on approval/)).toBeVisible()
    expect(screen.queryByText('Tighten the quota poller backoff')).toBeNull()
    await waitFor(() => expect(calls.layouts.at(-1)).toEqual({ surface: 'stack', rows: 4 }))

    fireEvent.click(await control(/Show 4 unread replies/))
    const list = await screen.findByRole('region', { name: 'Unread replies' })
    expect(within(list).getAllByText('ohmyc')).toHaveLength(3)
    expect(within(list).getByText('Failed')).toBeInTheDocument()
    expect(within(list).getAllByRole('button')[0]).toHaveAccessibleName(/Fix the heatmap/)
    await waitFor(() => expect(calls.layouts.at(-1)).toEqual({ surface: 'list', rows: 4 }))

    fireEvent.click(await control(/Task queue, 6/))
    expect(await screen.findByText('Refactor provider glyph imports')).toBeInTheDocument()
    const queue = await screen.findByRole('region', { name: 'Task queue' })
    expect(within(queue).getByText('Tighten the quota poller backoff')).toBeVisible()
    expect(within(queue).getByText('Needs approval')).toBeVisible()
    expect(within(queue).getByText('Failed')).toBeVisible()
    expect(within(queue).getByText('Interrupted')).toBeVisible()
    expect(within(queue).queryByText('Old exploration of skill tiers')).toBeNull()
    expect(calls.opened).toEqual([])
    expect(calls.viewed).toEqual([])
  })

  it('keeps a completed task in place until viewed and updates the bell from the same snapshot', async () => {
    let snapshot = assistantSnapshot()
    snapshot.agents = [snapshot.agents[0]!]
    const row = snapshot.agents[0]!.sessions[0]!
    row.status = 'working'
    row.unreadTurnId = null
    const calls = install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    fireEvent.click(await control(/Task queue, 1/))
    const task = await control(/Codex.*Tighten/)
    expect(task).toHaveTextContent('Working')

    snapshot = nextSnapshot(snapshot)
    Object.assign(snapshot.agents[0]!.sessions[0]!, { status: 'replied', unreadTurnId: 'done', replyPreview: 'Finished the fix' })
    queryClient.setQueryData(ASSISTANT_QUERY_KEY, snapshot)
    await control(/Unread replies, 1/)
    expect(await control(/Codex.*Tighten/)).toBe(task)
    expect(task).toHaveTextContent('Replied')
    expect(task).toHaveTextContent('Finished the fix')
    expect(await control(/OhMyC panel/)).toHaveAttribute('data-working', 'false')
    expect(calls.viewed).toEqual([])

    snapshot = nextSnapshot(snapshot)
    Object.assign(snapshot.agents[0]!.sessions[0]!, { status: 'recent', unreadTurnId: null })
    setMockHandler('assistant.snapshot', async () => snapshot)
    fireEvent.keyDown(task, { key: 'm' })
    expect(await screen.findByText('No tasks.')).toBeVisible()
    expect(calls.viewed).toEqual([{ agent: 'codex', sessionId: row.sessionId, turnId: 'done' }])
    expect(await control(/Unread replies, 0/)).toBeVisible()
  })

  it('previews a side reply without losing or acknowledging the work still in progress', async () => {
    const snapshot = assistantSnapshot()
    const session = snapshot.agents[0]!.sessions[0]!
    snapshot.agents = [{
      agent: 'antigravity',
      displayName: 'Antigravity',
      quotaProvider: 'antigravity',
      live: true,
      pendingSessions: 0,
      sessions: [{ ...session, agent: 'antigravity', title: 'Main', concurrentWork: true, unreadTurnId: 'btw-1', replyPreview: '侧会话已经完成。' }],
    }]
    const calls = install({ outcome: 'confirmed' }, snapshot)
    renderWithProviders(<AssistantPanel />)

    expect(await screen.findByText('侧会话已经完成。')).toBeVisible()
    fireEvent.click(await control(/Unread replies, 1/))
    expect(await screen.findByRole('region', { name: 'Unread replies' })).toHaveTextContent('侧会话已经完成。')
    fireEvent.click(await control(/Task queue, 1/))
    const list = await screen.findByRole('region', { name: 'Task queue' })
    expect(within(list).getByText('Working')).toBeVisible()
    expect(list).toHaveTextContent('Replied · 侧会话已经完成。')
    expect(within(list).getByRole('button', { name: /Mark Main viewed/ })).toBeVisible()
    fireEvent.click(within(list).getByRole('button', { name: /Antigravity.*Main/ }))
    await waitFor(() => expect(calls.opened).toEqual([
      { agent: 'antigravity', sessionId: session.sessionId, expectedTurnId: undefined },
    ]))
    expect(calls.viewed).toEqual([])
  })

  it('keeps idle T3 Code discoverable without inventing a quota or a session', async () => {
    const snapshot = assistantSnapshot()
    snapshot.agents = [{
      ...snapshot.agents[0]!,
      agent: 't3code',
      displayName: 'T3 Code',
      quotaProvider: null,
      sessions: [],
      pendingSessions: 0,
      live: true,
    }]
    install({ outcome: 'confirmed' }, snapshot)
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await control(/Agent quotas/))
    fireEvent.click(await control(/T3 Code, 0 sessions/))
    expect(await screen.findByText(/T3 Code is connected/)).toBeVisible()
    expect(await control(/Task queue, 0/)).toBeVisible()
  })

  it('opens a T3 Code reply by thread without attributing a provider quota or assuming a visit', async () => {
    const snapshot = assistantSnapshot()
    const agent = snapshot.agents[0]!
    const session = agent.sessions[0]!
    snapshot.agents = [{
      ...agent,
      agent: 't3code',
      displayName: 'T3 Code',
      quotaProvider: null,
      sessions: [{ ...session, agent: 't3code', sessionId: 'thread-1' }],
    }]
    const calls = install({ outcome: 'unconfirmed', reason: 'Visit pending' }, snapshot)
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await control(/Unread replies, 1/))
    fireEvent.click(await control(/T3 Code.*Tighten/))
    expect(await screen.findByText('Visit pending')).toBeInTheDocument()
    expect(calls.opened).toEqual([{ agent: 't3code', sessionId: 'thread-1', expectedTurnId: 'turn-9' }])
    expect(calls.viewed).toEqual([])
  })

  it('opens the newest unread agent first and remembers an explicit selection', async () => {
    const snapshot = assistantSnapshot()
    snapshot.agents[1]!.sessions[1]!.lastActivityAtMs = Date.now()
    const calls = install({ outcome: 'confirmed' }, snapshot)
    renderWithProviders(<AssistantPanel />)

    await control(/Unread replies, 4/)
    fireEvent.click(await control(/OhMyC panel/))
    expect(await screen.findByRole('listbox', { name: /OpenCode/ })).toBeInTheDocument()
    fireEvent.click(await agentButton(/^Codex/))
    fireEvent.keyDown(document.body, { key: 'Escape' })
    fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(screen.queryByRole('listbox')).toBeNull()
    fireEvent.click(await control(/OhMyC panel/))
    expect(await screen.findByRole('listbox', { name: /Codex/ })).toBeInTheDocument()
    expect(calls.opened).toEqual([])
    expect(calls.viewed).toEqual([])
  })

  it('keeps the three controls available when idle and falls back to the first visible agent', async () => {
    const snapshot = assistantSnapshot()
    snapshot.agents = [snapshot.agents[2]!]
    const calls = install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    await waitFor(() => expect(queryClient.getQueryData(ASSISTANT_QUERY_KEY)).toBeDefined())
    expect(await control(/Unread replies, 0/)).toHaveTextContent('')
    expect(await control(/OhMyC panel/)).toHaveAttribute('data-working', 'false')
    expect(calls.layouts.at(-1)).toEqual({ surface: 'mini', rows: 0 })
    fireEvent.click(await control(/Unread replies, 0/))
    expect(await screen.findByText('No unread replies.')).toBeInTheDocument()
    await waitFor(() => expect(calls.layouts.at(-1)).toEqual({ surface: 'list', rows: 1 }))
    fireEvent.click(await control(/Task queue, 0/))
    expect(screen.getByText('No tasks.')).toBeInTheDocument()
    fireEvent.click(await control(/OhMyC panel/))
    expect(await screen.findByText('No open sessions.')).toBeInTheDocument()
  })

  it('dismisses a stack until a new unread turn arrives, even at the same count', async () => {
    const snapshot = assistantSnapshot()
    const calls = install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    await control(/Show 4 unread/)
    fireEvent.keyDown(document.body, { key: 'Escape' })
    expect(screen.queryByRole('region', { name: 'Unread replies' })).toBeNull()
    expect(await control(/Unread replies, 4/)).toHaveTextContent('4')
    const next = nextSnapshot(snapshot)
    next.agents[0]!.sessions[0]!.unreadTurnId = 'new-turn'
    queryClient.setQueryData(ASSISTANT_QUERY_KEY, next)
    await control(/Show 4 unread/)
    expect(calls.viewed).toEqual([])
  })

  it('closes a one-reply list to Mini until the next turn, keeping the bell unread', async () => {
    const snapshot = assistantSnapshot()
    snapshot.agents = [snapshot.agents[0]!]
    const calls = install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    await control(/Codex.*Tighten/)
    const bell = await control(/Unread replies, 1/)
    fireEvent.click(bell)
    await waitFor(() => expect(calls.layouts.at(-1)?.surface).toBe('list'))
    await act(async () => {
      fireEvent.click(bell)
    })
    expect(calls.layouts.at(-1)).toEqual({ surface: 'mini', rows: 0 })
    expect(screen.queryByRole('region', { name: 'Unread replies' })).toBeNull()
    expect(bell).toHaveTextContent('1')
    expect(calls.viewed).toEqual([])
    expect(calls.opened).toEqual([])

    const next = nextSnapshot(snapshot)
    next.agents[0]!.sessions[0]!.unreadTurnId = 'next-turn'
    queryClient.setQueryData(ASSISTANT_QUERY_KEY, next)
    expect(await control(/Codex.*Tighten/)).toBeVisible()
  })

  it.each([
    [/Task queue/, /Task queue/],
    [/Agent quotas/, /Agent quotas/],
    [/OhMyC panel/, /Agent quotas/],
    [/OhMyC panel/, /OhMyC panel/],
  ])('returns from %s to bare Mini via %s', async (open, close) => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    await control(/Show 4 unread/)
    fireEvent.click(await control(open))
    const active = await control(close)
    expect(active).toHaveAttribute('aria-expanded', 'true')
    await act(async () => {
      fireEvent.click(active)
    })
    expect(calls.layouts.at(-1)?.surface).toBe('mini')
    expect(await control(/Unread replies, 4/)).toHaveTextContent('4')
    expect(calls.viewed).toEqual([])
  })

  it('opens the second session when it replies first in the same project', async () => {
    const snapshot = assistantSnapshot()
    const codex = snapshot.agents[0]!
    snapshot.agents = [codex]
    codex.sessions[0]!.unreadTurnId = null
    codex.sessions[0]!.status = 'working'
    const second = codex.sessions[1]!
    second.status = 'replied'
    second.unreadTurnId = 'turn-10'
    const calls = install({ outcome: 'unconfirmed', reason: 'Could not verify the terminal tab' }, snapshot)
    renderWithProviders(<AssistantPanel />)

    fireEvent.click(await control(/Codex.*Explain the release workflow/))
    expect(await screen.findByText('Could not verify the terminal tab')).toBeInTheDocument()
    expect(calls.opened).toEqual([{ agent: 'codex', sessionId: 'cx-2', expectedTurnId: 'turn-10' }])
    expect(calls.viewed).toEqual([])
    fireEvent.click(await control(/^Mark Explain/))
    await waitFor(() => expect(calls.viewed).toEqual([{ agent: 'codex', sessionId: 'cx-2', turnId: 'turn-10' }]))
  })

  it('keys list navigation, jumps, notices and explicit reads by agent as well as session', async () => {
    const snapshot = assistantSnapshot()
    const newest = snapshot.agents[0]!.sessions[0]!
    newest.sessionId = 'ses_2'
    newest.lastActivityAtMs = Date.now()
    snapshot.agents[1]!.sessions[1]!.lastActivityAtMs = Date.now() - 5000
    const calls = install({ outcome: 'unavailable', reason: 'No tab' }, snapshot)
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await control(/Unread replies, 4/))
    const first = await control(/Codex.*Tighten/)
    const second = await control(/OpenCode.*Fix the heatmap/)
    expect(first).toHaveFocus()
    fireEvent.keyDown(first, { key: 'ArrowDown' })
    expect(second).toHaveFocus()
    fireEvent.click(second)
    await waitFor(() => expect(second).toHaveTextContent('No tab'))
    expect(first).not.toHaveTextContent('No tab')
    expect(calls.opened).toEqual([{ agent: 'opencode', sessionId: 'ses_2', expectedTurnId: 'turn-2' }])
    fireEvent.keyDown(second, { key: 'ArrowUp' })
    fireEvent.keyDown(first, { key: 'm' })
    await waitFor(() => expect(calls.viewed).toEqual([{ agent: 'codex', sessionId: 'ses_2', turnId: 'turn-9' }]))
  })

  it('keeps a newer view open when a previous jump finishes', async () => {
    install({ outcome: 'confirmed' })
    let finish!: (outcome: JumpOutcome) => void
    const result = new Promise<JumpOutcome>((resolve) => {
      finish = resolve
    })
    const open = vi.fn(() => result)
    setMockHandler('assistant.open_session', open)
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await control(/Unread replies, 4/))
    fireEvent.click(await control(/Codex.*Tighten/))
    await waitFor(() => expect(open).toHaveBeenCalledOnce())
    fireEvent.click(await control(/Task queue, 6/))
    await act(async () => {
      finish({ outcome: 'confirmed' })
    })
    expect(screen.getByText('Refactor provider glyph imports')).toBeVisible()
  })

  it('moves focus to the next unread reply after M and back to the bell when empty', async () => {
    let snapshot = assistantSnapshot()
    snapshot.agents = [snapshot.agents[0]!]
    snapshot.agents[0]!.sessions[1]!.unreadTurnId = 'turn-10'
    install({ outcome: 'confirmed' }, snapshot)
    setMockHandler('assistant.snapshot', async () => snapshot)
    setMockHandler('assistant.mark_viewed', async ({ agent, sessionId, turnId }) => {
      snapshot = nextSnapshot(snapshot)
      const row = snapshot.agents[0]!.sessions.find(s => s.agent === agent && s.sessionId === sessionId && s.unreadTurnId === turnId)!
      row.unreadTurnId = null
      return true
    })
    renderWithProviders(<AssistantPanel />)
    const bell = await control(/Unread replies, 2/)
    fireEvent.click(bell)

    expect(await control(/Codex.*Tighten/)).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'm' })
    await control(/Unread replies, 1/)
    expect(await control(/Codex.*Explain/)).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'M' })
    await control(/Unread replies, 0/)
    expect(bell).toHaveFocus()
  })

  it('leaves focus on Mini when a reply disappears after focus moved away', async () => {
    const snapshot = assistantSnapshot()
    install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    fireEvent.click(await control(/Unread replies, 4/))
    expect(await control(/Codex.*Tighten/)).toHaveFocus()
    const working = await control(/Task queue, 6/)
    working.focus()
    const next = nextSnapshot(snapshot)
    next.agents[0]!.sessions[0]!.unreadTurnId = null
    queryClient.setQueryData(ASSISTANT_QUERY_KEY, next)
    await control(/Unread replies, 3/)
    expect(working).toHaveFocus()
  })

  it('keeps Mini mounted and waits for the working list viewport before moving focus', async () => {
    install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    await agentButton(/^OpenCode/)
    const working = await control(/Task queue, 6/)
    const panel = screen.getByTestId('assistant-panel')
    const finishList = delayNextLayout()

    working.focus()
    fireEvent.click(working)
    expect(screen.queryByRole('region', { name: 'Task queue' })).toBeNull()
    expect(working).toHaveFocus()
    expect(panel.style.position).toBe('')

    await finishList({ expanded: true, mirrored: true, miniTop: 0, viewport: { left: 202, top: 300, width: 520, height: 100 } })
    expect(await control(/Migrate timeline ingest to events/)).toHaveFocus()
    expect(working).toBeInTheDocument()
    expect(panel).toHaveStyle({ position: 'absolute', left: '202px', top: '300px', width: '520px', height: '100px' })
    expect(panel).toHaveClass('flex-row-reverse')

    const finishRail = delayNextLayout()
    fireEvent.click(await control(/^Agent quotas/))
    expect(screen.queryByRole('navigation', { name: 'Agents' })).toBeNull()
    await finishRail({ expanded: true, mirrored: false, miniTop: 150 })
    expect(screen.getByRole('navigation', { name: 'Agents' })).toBeVisible()
    expect(panel.style.position).toBe('')
    expect(working).toBeInTheDocument()
  })

  it('waits for the new list height on a switch but keeps focus when live rows change', async () => {
    const snapshot = assistantSnapshot()
    install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    fireEvent.click(await control(/Task queue, 6/))
    await control(/Refactor provider glyph imports/)

    const bell = await control(/Unread replies, 4/)
    const finishUnread = delayNextLayout()
    bell.focus()
    fireEvent.click(bell)
    expect(screen.queryByRole('region', { name: 'Unread replies' })).toBeNull()
    expect(bell).toHaveFocus()
    await finishUnread({ expanded: true, mirrored: false, miniTop: 90 })
    const first = await control(/Codex.*Tighten/)
    expect(first).toHaveFocus()

    const finishUpdate = delayNextLayout()
    const next = nextSnapshot(snapshot)
    next.agents[0]!.sessions[1]!.unreadTurnId = 'new-turn'
    queryClient.setQueryData(ASSISTANT_QUERY_KEY, next)
    await control(/Unread replies, 5/)
    expect(first).toHaveFocus()
    await finishUpdate({ expanded: true, mirrored: false, miniTop: 126 })
    expect(first).toHaveFocus()
  })

  it('keeps focus on the rail when Escape cancels a pending queue layout', async () => {
    install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    const opencode = await agentButton(/^OpenCode/)
    const finishQueue = delayNextLayout()

    fireEvent.click(opencode)
    expect(screen.queryByRole('listbox')).toBeNull()
    await act(async () => {
      fireEvent.keyDown(document.body, { key: 'Escape' })
    })
    await finishQueue({ expanded: true, mirrored: true, miniTop: 120 })
    expect(opencode).toHaveFocus()
    expect(screen.getByTestId('assistant-panel')).not.toHaveClass('flex-row-reverse')
    expect(screen.queryByRole('listbox')).toBeNull()
  })

  it('previews quotas only on the idle quota control and lets a click pin the rail', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    const computer = await control(/OhMyC panel/)
    const quotas = await control(/^Agent quotas, 1/)
    const panel = screen.getByTestId('assistant-panel')
    vi.useFakeTimers()
    try {
      fireEvent.mouseEnter(computer)
      await act(() => vi.advanceTimersByTimeAsync(400))
      expect(calls.layouts.at(-1)?.surface).toBe('stack')
      fireEvent.mouseLeave(computer)
      fireEvent.mouseEnter(quotas, { buttons: 1 })
      await act(() => vi.advanceTimersByTimeAsync(400))
      expect(calls.layouts.at(-1)?.surface).toBe('stack')
      fireEvent.mouseLeave(quotas)

      fireEvent.mouseEnter(quotas)
      await act(() => vi.advanceTimersByTimeAsync(400))
      expect(calls.layouts.at(-1)?.surface).toBe('hoverRail')
      fireEvent.mouseLeave(panel)
      await act(() => vi.advanceTimersByTimeAsync(200))
      expect(calls.layouts.at(-1)?.surface).toBe('stack')
      fireEvent.mouseEnter(quotas)
      await act(() => vi.advanceTimersByTimeAsync(400))
      expect(calls.layouts.at(-1)?.surface).toBe('hoverRail')
      fireEvent.click(quotas, { detail: 1 })
      fireEvent.mouseLeave(panel)
      await act(() => vi.advanceTimersByTimeAsync(200))
      expect(calls.layouts.at(-1)?.surface).toBe('rail')
    } finally {
      vi.useRealTimers()
    }
  })

  it('ignores quota re-entry from a window resize until the pointer leaves and returns', async () => {
    const snapshot = assistantSnapshot()
    snapshot.agents = [snapshot.agents[2]!]
    const calls = install({ outcome: 'confirmed' }, snapshot)
    renderWithProviders(<AssistantPanel />)
    const quotas = await control(/^Agent quotas/)
    const point = { screenX: 221, screenY: 934, clientX: 626, clientY: 379 }
    fireEvent.click(quotas, { ...point, detail: 1 })
    await screen.findByRole('navigation', { name: 'Agents' })
    vi.useFakeTimers()
    try {
      fireEvent.click(quotas, { ...point, detail: 1 })
      for (const drift of [0, 1]) {
        fireEvent.mouseLeave(quotas, { ...point, clientX: 24, clientY: 79 })
        fireEvent.mouseEnter(quotas, { ...point, clientX: point.clientX + drift, screenX: point.screenX + drift })
        await act(() => vi.advanceTimersByTimeAsync(400))
        expect(calls.layouts.at(-1)?.surface).toBe('mini')
      }

      fireEvent.click(quotas, { ...point, detail: 1 })
      expect(quotas).toHaveAttribute('aria-expanded', 'true')
      fireEvent.click(quotas, { ...point, detail: 1 })
      fireEvent.mouseLeave(quotas, { ...point, screenX: 250 })
      fireEvent.mouseEnter(quotas, point)
      await act(() => vi.advanceTimersByTimeAsync(400))
      expect(calls.layouts.at(-1)?.surface).toBe('hoverRail')
    } finally {
      vi.useRealTimers()
    }
  })

  it('hands even a short drag to the window on press and ignores the release click', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    const computer = await control(/OhMyC panel/)
    await control(/Show 4 unread/)
    const first = { button: 0, detail: 1, clientX: 10, clientY: 10 }
    fireEvent.mouseDown(computer, { ...first, button: 2, buttons: 2 })
    fireEvent.mouseUp(computer, { ...first, button: 2 })
    expect(calls.drags).toBe(0)
    fireEvent.mouseDown(computer, { ...first, buttons: 1 })
    await waitFor(() => expect(calls.drags).toBe(1))
    fireEvent.mouseMove(computer, { buttons: 1, clientX: 12, clientY: 10 })
    fireEvent.mouseUp(computer, { ...first, clientX: 12 })
    fireEvent.click(computer, { ...first, clientX: 12 })
    expect(screen.queryByRole('listbox')).toBeNull()
    expect(calls.opened).toEqual([])

    fireEvent.mouseDown(computer, { ...first, buttons: 1 })
    fireEvent.mouseMove(computer, { buttons: 1, clientX: 16, clientY: 10 })
    fireEvent.mouseMove(computer, { buttons: 1, clientX: 24, clientY: 10 })
    fireEvent.mouseUp(computer, { ...first, clientX: 24 })
    fireEvent.click(computer, { ...first, clientX: 24 })
    await waitFor(() => expect(calls.drags).toBe(2))
    expect(screen.queryByRole('listbox')).toBeNull()

    fireEvent.click(computer, { detail: 0 })
    expect(await screen.findByRole('listbox')).toBeVisible()
    fireEvent.mouseDown(await screen.findByTestId('assistant-rail-drag'))
    await waitFor(() => expect(calls.drags).toBe(3))
  })

  it.each([1, 3])('opens on double-click and closes once on the next click (detail %i)', async (detail) => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    const computer = await control(/OhMyC panel/)
    await control(/Show 4 unread/)
    const first = { button: 0, detail: 1, clientX: 10, clientY: 10 }
    const second = { ...first, detail: 2 }
    fireEvent.mouseDown(computer, { ...first, buttons: 1 })
    fireEvent.mouseUp(computer, first)
    fireEvent.click(computer, first)
    expect(screen.queryByRole('listbox')).toBeNull()
    fireEvent.mouseDown(computer, { ...second, buttons: 1 })
    expect(screen.queryByRole('listbox')).toBeNull()
    fireEvent.mouseUp(computer, second)
    expect(await screen.findByRole('listbox')).toBeVisible()
    fireEvent.click(computer, second)
    fireEvent.doubleClick(computer, second)
    expect(screen.getByRole('listbox')).toBeVisible()
    expect(calls.drags).toBe(1)
    expect(calls.layouts.filter(layout => layout.surface === 'panel')).toHaveLength(1)

    const close = { ...first, detail }
    const extra = { ...first, detail: detail + 1 }
    fireEvent.mouseDown(computer, { ...close, buttons: 1 })
    expect(screen.getByRole('listbox')).toBeVisible()
    fireEvent.mouseUp(computer, close)
    expect(computer).toHaveAttribute('aria-expanded', 'false')
    fireEvent.click(computer, close)
    fireEvent.mouseDown(computer, { ...extra, buttons: 1 })
    fireEvent.mouseUp(computer, extra)
    fireEvent.click(computer, extra)
    await act(async () => {
      fireEvent.doubleClick(computer, extra)
    })
    expect(calls.layouts.at(-1)?.surface).toBe('mini')
    expect(calls.layouts.filter(layout => layout.surface === 'panel')).toHaveLength(1)
    expect(calls.opened).toEqual([])
  })

  it('keeps the panel open on short drags even if Mini follows the pointer', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    await control(/Show 4 unread/)
    const computer = await control(/OhMyC panel/)
    fireEvent.click(computer, { detail: 0 })
    await screen.findByRole('listbox')
    const press = { detail: 1, clientX: 10, clientY: 10, screenX: 200, screenY: 300 }
    fireEvent.mouseDown(computer, { ...press, buttons: 1 })
    fireEvent.mouseUp(computer, { ...press, screenX: 201 })
    fireEvent.click(computer, { ...press, screenX: 201 })
    expect(screen.getByRole('listbox')).toBeVisible()
    await waitFor(() => expect(calls.drags).toBe(1))

    fireEvent.mouseDown(computer, { ...press, buttons: 1 })
    fireEvent.mouseMove(computer, { ...press, buttons: 1, clientX: 12 })
    fireEvent.mouseUp(computer, press)
    expect(screen.getByRole('listbox')).toBeVisible()

    const second = { ...press, detail: 2 }
    fireEvent.mouseDown(computer, { ...second, buttons: 1 })
    fireEvent.mouseMove(computer, { ...second, buttons: 1, clientX: 12 })
    fireEvent.mouseUp(computer, { ...second, clientX: 12 })
    fireEvent.click(computer, { ...second, clientX: 12 })
    expect(screen.getByRole('listbox')).toBeVisible()
    expect(calls.opened).toEqual([])
  })

  it('fades only the edges with hidden cards and returns focus to the bell on Escape', async () => {
    install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    const bell = await control(/Unread replies, 4/)
    fireEvent.click(bell)
    const list = await screen.findByRole('region', { name: 'Unread replies' })
    expect(list.style.maskImage).toBe('none')
    Object.defineProperties(list, { clientHeight: { value: 200 }, scrollHeight: { value: 280 } })
    fireEvent.scroll(list)
    expect(list.style.maskImage).toMatch(/black, .*transparent\)$/)
    fireEvent.scroll(list, { target: { scrollTop: 45 } })
    expect(list.style.maskImage).toMatch(/transparent, .*transparent\)$/)
    fireEvent.scroll(list, { target: { scrollTop: 80 } })
    expect(list.style.maskImage).toMatch(/transparent, .*black\)$/)
    await act(async () => {
      fireEvent.keyDown(list, { key: 'Escape' })
    })
    expect(bell).toHaveFocus()
    expect(screen.queryByRole('region', { name: 'Unread replies' })).toBeNull()
    expect(bell).toHaveTextContent('4')
  })

  it('pins a rail with quota and a pending badge only where needed', async () => {
    install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)

    const opencode = await agentButton(/^OpenCode/)
    expect(opencode).toHaveAccessibleName(/1 waiting on approval/)
    fireEvent.keyDown(opencode, { key: 'ArrowDown' })
    expect(await agentButton(/^Cursor/)).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'ArrowUp' })
    expect(opencode).toHaveFocus()
    expect(screen.getByTestId('assistant-badge-opencode')).toHaveTextContent('1')
    expect(screen.queryByTestId('assistant-badge-codex')).toBeNull()
    expect(screen.getByTestId('assistant-panel')).toHaveAttribute('data-expanded', 'false')
    expect(screen.queryByRole('listbox')).toBeNull()
  })

  it('expands on an agent, switches agents, and collapses on the active one', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)

    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')
    expect(within(list).getAllByRole('option')).toHaveLength(6)
    expect(screen.getByText('6 sessions')).toBeInTheDocument()
    expect(screen.queryByText(/Local|Attention first|signals/i)).toBeNull()

    fireEvent.click(await agentButton(/^Codex/))
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(2))
    expect(calls.layouts.at(-1)?.surface).toBe('panel')

    fireEvent.click(await agentButton(/^Codex/))
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
    expect(calls.layouts.at(-1)?.surface).toBe('rail')
  })

  it('escape collapses and returns focus to the agent button', async () => {
    install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    const opencode = await agentButton(/^OpenCode/)
    fireEvent.click(opencode)
    await screen.findByRole('listbox')

    fireEvent.keyDown(globalThis.document.body, { key: 'Escape' })
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
    await waitFor(() => expect(opencode).toHaveFocus())
  })

  it('arrow keys move the selection and enter opens the clicked turn', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')

    fireEvent.keyDown(list, { key: 'ArrowDown' })
    expect(within(list).getAllByRole('option')[1]).toHaveAttribute('aria-selected', 'true')
    fireEvent.keyDown(list, { key: 'ArrowUp' })
    fireEvent.keyDown(list, { key: 'ArrowUp' })
    expect(within(list).getAllByRole('option')[0]).toHaveAttribute('aria-selected', 'true')
    fireEvent.keyDown(list, { key: 'ArrowDown' })
    fireEvent.keyDown(list, { key: 'Enter' })

    await waitFor(() => expect(calls.opened).toEqual([{ agent: 'opencode', sessionId: 'ses_2', expectedTurnId: 'turn-2' }]))
    // A confirmed landing collapses the panel.
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
  })

  it('opens the initially highlighted session after a live reorder in the same project', async () => {
    const snapshot = assistantSnapshot()
    const calls = install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^Codex/))
    const list = await screen.findByRole('listbox')
    expect(within(list).getByRole('option', { selected: true })).toHaveTextContent('Tighten')

    const next = nextSnapshot(snapshot)
    next.agents[0]!.sessions.reverse()
    queryClient.setQueryData(ASSISTANT_QUERY_KEY, next)
    await waitFor(() => expect(within(list).getAllByRole('option')[0]).toHaveTextContent('Explain'))
    fireEvent.keyDown(document.activeElement!, { key: 'Enter' })
    await waitFor(() => expect(calls.opened).toEqual([{ agent: 'codex', sessionId: 'cx-1', expectedTurnId: 'turn-9' }]))
  })

  it('selects a neighbor when a session disappears and follows it across later updates', async () => {
    const snapshot = assistantSnapshot()
    const calls = install({ outcome: 'confirmed' }, snapshot)
    const { queryClient } = renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')
    fireEvent.keyDown(list, { key: 'ArrowDown' })
    const next = nextSnapshot(snapshot)
    next.agents[1]!.sessions.splice(1, 1)
    queryClient.setQueryData(ASSISTANT_QUERY_KEY, next)
    await waitFor(() => expect(within(list).getAllByRole('option')).toHaveLength(5))
    expect(within(list).getByRole('option', { selected: true })).toHaveTextContent('Bump tauri')

    queryClient.setQueryData(ASSISTANT_QUERY_KEY, { ...snapshot, revision: next.revision + 1 })
    await waitFor(() => expect(within(list).getAllByRole('option')).toHaveLength(6))
    fireEvent.keyDown(document.activeElement!, { key: 'Enter' })
    await waitFor(() => expect(calls.opened).toEqual([{ agent: 'opencode', sessionId: 'ses_3', expectedTurnId: 'turn-5' }]))
  })

  it('moves keyboard focus from Mark viewed to the highlighted session on ArrowDown', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')
    const mark = within(list).getByRole('button', { name: /Mark Fix the heatmap/ })
    act(() => mark.focus())
    fireEvent.keyDown(mark, { key: 'ArrowDown' })
    expect(within(list).getByRole('option', { selected: true })).toHaveTextContent('Bump tauri')
    expect(list).toHaveFocus()
    fireEvent.keyDown(document.activeElement!, { key: 'Enter' })
    await waitFor(() => expect(calls.opened).toEqual([{ agent: 'opencode', sessionId: 'ses_3', expectedTurnId: 'turn-5' }]))
    expect(calls.viewed).toEqual([])
  })

  it('an unconfirmed jump keeps the panel open, keeps unread, and says why', async () => {
    const calls = install({ outcome: 'unconfirmed', reason: 'Terminal tab not confirmed in front' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')

    fireEvent.click(within(list).getByText('Fix the heatmap corner marks'))
    const row = within(list).getAllByRole('option')[1]!
    await waitFor(() => expect(within(row).getByText('Terminal tab not confirmed in front')).toBeInTheDocument())
    expect(screen.getByRole('listbox')).toBeInTheDocument()
    expect(within(row).getByText('Replied')).toBeInTheDocument()
    expect(calls.opened).toEqual([{ agent: 'opencode', sessionId: 'ses_2', expectedTurnId: 'turn-2' }])
    expect(calls.viewed).toEqual([])
  })

  it('a session with nothing to jump to reports it and changes nothing', async () => {
    const calls = install({ outcome: 'unavailable', reason: 'No active session attached' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')

    fireEvent.click(within(list).getByText('Old exploration of skill tiers'))
    expect(await within(list).findByText('No active session attached')).toBeInTheDocument()
    expect(calls.opened).toEqual([{ agent: 'opencode', sessionId: 'ses_6', expectedTurnId: undefined }])
    expect(calls.viewed).toEqual([])
  })

  describe.each(['queue', 'cards'])('%s mark viewed shortcut', (view) => {
    it.each([
      { name: 'Ctrl+M', event: { key: 'm', ctrlKey: true }, marks: false },
      { name: 'Alt+M', event: { key: 'm', altKey: true }, marks: false },
      { name: 'Meta+M', event: { key: 'm', metaKey: true }, marks: false },
      { name: 'Shift+M', event: { key: 'M', shiftKey: true }, marks: true },
    ])('handles $name', async ({ event, marks }) => {
      const snapshot = assistantSnapshot()
      snapshot.agents = [snapshot.agents[0]!]
      const calls = install({ outcome: 'confirmed' }, snapshot)
      renderWithProviders(<AssistantPanel />)
      // Mini is interactive before the first snapshot. With no preferred agent it opens the rail.
      const unread = await control(/Unread replies, 1/)
      fireEvent.click(view === 'queue' ? await control(/OhMyC panel/) : unread)
      const target = view === 'queue' ? await screen.findByRole('listbox') : await control(/Codex.*Tighten/)
      await waitFor(() => expect(target).toHaveFocus())

      await act(async () => {
        fireEvent.keyDown(target, event)
      })
      expect(calls.viewed).toEqual(marks ? [{ agent: 'codex', sessionId: 'cx-1', turnId: 'turn-9' }] : [])
      expect(calls.opened).toEqual([])
    })
  })

  it('mark viewed works by pointer and by m, only for the unread turn shown', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')

    fireEvent.click(screen.getByRole('button', { name: 'Mark Fix the heatmap corner marks viewed' }))
    await waitFor(() => expect(calls.viewed).toEqual([{ agent: 'opencode', sessionId: 'ses_2', turnId: 'turn-2' }]))
    expect(calls.opened).toEqual([])

    // The first row needs approval and has no unread turn: m does nothing.
    fireEvent.keyDown(list, { key: 'ArrowUp' })
    fireEvent.keyDown(list, { key: 'ArrowUp' })
    fireEvent.keyDown(list, { key: 'm' })
    fireEvent.keyDown(list, { key: 'ArrowDown' })
    fireEvent.keyDown(list, { key: 'ArrowDown' })
    fireEvent.keyDown(list, { key: 'm' })
    await waitFor(() => expect(calls.viewed).toHaveLength(2))
    expect(calls.viewed[1]).toEqual({ agent: 'opencode', sessionId: 'ses_3', turnId: 'turn-5' })
  })

  it('pressing Enter while focused on the mark-viewed button does not open the session', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    await screen.findByRole('listbox')

    const markBtn = screen.getByRole('button', { name: 'Mark Fix the heatmap corner marks viewed' })
    fireEvent.focus(markBtn)
    const notCancelled = fireEvent.keyDown(markBtn, { key: 'Enter' })

    expect(notCancelled).toBe(true)
    expect(calls.opened).toEqual([])
  })

  it('puts the queue left of the rail when the window is mirrored', async () => {
    install({ outcome: 'confirmed' }, assistantSnapshot(), true)
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    await screen.findByRole('listbox')
    await waitFor(() => expect(screen.getByTestId('assistant-panel').className).toContain('flex-row-reverse'))
    const computer = await control(/OhMyC panel/)
    expect(computer.parentElement).toHaveStyle({ marginTop: '120px' })
  })

  it('shows an em dash, not zero, when quota is unknown', async () => {
    install({ outcome: 'confirmed' })
    setMockHandler('quota.list', async () => [])
    renderWithProviders(<AssistantPanel />)
    const opencode = await agentButton(/^OpenCode/)
    expect(opencode).toHaveAccessibleName(/quota unknown/)
    expect(within(opencode).getByText('—')).toBeInTheDocument()
  })
})

describe('assistant format helpers', () => {
  it('formats relative time compactly', () => {
    const now = 1_000_000_000
    expect(formatRelative(now - 20_000, now)).toBe('now')
    expect(formatRelative(now - 2 * 60_000, now)).toBe('2m')
    expect(formatRelative(now - 61 * 60_000, now)).toBe('1h')
    expect(formatRelative(now - 49 * 60 * 60_000, now)).toBe('2d')
  })

  it('takes the highest account-level window and ignores model-specific ones', () => {
    const claude = quotaSnapshots().find(s => s.provider === 'claude')
    expect(railPercent(claude)).toBe(61)
    expect(railPercent(quotaSnapshots().find(s => s.provider === ('none' as never)))).toBeNull()
  })
})
