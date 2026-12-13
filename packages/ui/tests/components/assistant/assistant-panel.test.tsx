import {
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
import { __setTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'
import { assistantSnapshot } from '@/stories/fixtures/assistant'
import { quotaSnapshots } from '@/stories/fixtures/quota'

import type { AssistantSnapshot, JumpOutcome } from '@/hooks/use-assistant'

// Keep jsdom's selector engine away from third-party icon markup.
vi.mock('@/components/settings/provider-glyph', () => ({ ProviderGlyph: () => null }))

interface Calls {
  expanded: boolean[]
  opened: Array<{ sessionId: string; expectedTurnId?: string }>
  viewed: Array<{ sessionId: string; turnId: string }>
}

function install(outcome: JumpOutcome, snapshot: AssistantSnapshot = assistantSnapshot(), mirrored = false): Calls {
  const calls: Calls = { expanded: [], opened: [], viewed: [] }
  setMockHandler('assistant.snapshot', async () => snapshot)
  setMockHandler('quota.list', async () => quotaSnapshots())
  setMockHandler('assistant.set_expanded', async ({ expanded }) => {
    calls.expanded.push(expanded)
    return { expanded, mirrored: expanded && mirrored }
  })
  setMockHandler('assistant.open_session', async ({ sessionId, expectedTurnId }) => {
    calls.opened.push({ sessionId, expectedTurnId })
    return outcome
  })
  setMockHandler('assistant.mark_viewed', async ({ sessionId, turnId }) => {
    calls.viewed.push({ sessionId, turnId })
    return true
  })
  setMockHandler('assistant.start_drag', async () => null)
  return calls
}

const agentButton = (name: RegExp) => screen.findByRole('button', { name })

describe('AssistantPanel', () => {
  beforeEach(() => {
    __setTransportForTests('mock')
  })
  afterEach(() => {
    resetMock()
  })

  it('starts as a rail with quota and a pending badge only where needed', async () => {
    install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)

    const opencode = await agentButton(/^OpenCode/)
    expect(opencode).toHaveAccessibleName(/1 waiting on approval/)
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
    expect(calls.expanded.filter(Boolean)).toHaveLength(1)

    fireEvent.click(await agentButton(/^Codex/))
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
    expect(calls.expanded.at(-1)).toBe(false)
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

    await waitFor(() => expect(calls.opened).toEqual([{ sessionId: 'ses_2', expectedTurnId: 'turn-2' }]))
    // A confirmed landing collapses the panel.
    await waitFor(() => expect(screen.queryByRole('listbox')).toBeNull())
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
    expect(calls.viewed).toEqual([])
  })

  it('a session with nothing to jump to reports it and changes nothing', async () => {
    const calls = install({ outcome: 'unavailable', reason: 'No active session attached' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')

    fireEvent.click(within(list).getByText('Old exploration of skill tiers'))
    expect(await within(list).findByText('No active session attached')).toBeInTheDocument()
    expect(calls.opened).toEqual([{ sessionId: 'ses_6', expectedTurnId: undefined }])
    expect(calls.viewed).toEqual([])
  })

  it('mark viewed works by pointer and by m, only for the unread turn shown', async () => {
    const calls = install({ outcome: 'confirmed' })
    renderWithProviders(<AssistantPanel />)
    fireEvent.click(await agentButton(/^OpenCode/))
    const list = await screen.findByRole('listbox')

    fireEvent.click(screen.getByRole('button', { name: 'Mark Fix the heatmap corner marks viewed' }))
    await waitFor(() => expect(calls.viewed).toEqual([{ sessionId: 'ses_2', turnId: 'turn-2' }]))
    expect(calls.opened).toEqual([])

    // The first row needs approval and has no unread turn: m does nothing.
    fireEvent.keyDown(list, { key: 'ArrowUp' })
    fireEvent.keyDown(list, { key: 'ArrowUp' })
    fireEvent.keyDown(list, { key: 'm' })
    fireEvent.keyDown(list, { key: 'ArrowDown' })
    fireEvent.keyDown(list, { key: 'ArrowDown' })
    fireEvent.keyDown(list, { key: 'm' })
    await waitFor(() => expect(calls.viewed).toHaveLength(2))
    expect(calls.viewed[1]).toEqual({ sessionId: 'ses_3', turnId: 'turn-5' })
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
    expect(screen.getByTestId('assistant-panel').className).toContain('flex-row-reverse')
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
