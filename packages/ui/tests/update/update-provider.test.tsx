import {
  act,
  render,
  renderHook,
  screen,
  waitFor,
} from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import {
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { UpdateProvider } from '@/update/update-provider'
import { useUpdateCommands } from '@/update/use-update-commands'

import type { UpdateEnvelope } from '@/update/update-state'
import type { PropsWithChildren } from 'react'

const mocks = vi.hoisted(() => ({
  request: vi.fn(),
  subscribe: vi.fn(),
  toast: vi.fn(),
}))

vi.mock('@/lib/transport', () => ({ request: mocks.request }))
vi.mock('@/lib/tauri-event-bridge', () => ({ subscribe: mocks.subscribe }))
vi.mock('sonner', () => ({ toast: mocks.toast }))

let publish: ((envelope: UpdateEnvelope) => void) | undefined

const ready: UpdateEnvelope = {
  revision: 1,
  snapshot: {
    status: 'ready',
    channel: 'canary',
    currentVersion: '0.2.0',
    release: { version: '0.2.1-canary.8', notes: '## Notes' },
  },
}

function wrapper({ children }: PropsWithChildren) {
  return <UpdateProvider>{children}</UpdateProvider>
}

describe('UpdateProvider', () => {
  beforeEach(() => {
    publish = undefined
    mocks.request.mockReset()
    mocks.subscribe.mockReset()
    mocks.toast.mockReset()
    mocks.subscribe.mockImplementation(async (_event, handler) => {
      publish = handler
      return vi.fn()
    })
    mocks.request.mockResolvedValue(ready)
  })

  it('subscribes before reading the initial snapshot', async () => {
    render(<UpdateProvider><span>Application</span></UpdateProvider>)

    await waitFor(() => expect(mocks.request).toHaveBeenCalledWith('update.get_state', {}))
    expect(mocks.subscribe).toHaveBeenCalledWith('update:changed', expect.any(Function))
    const initialRead = mocks.request.mock.calls.findIndex(([wire]) => wire === 'update.get_state')
    expect(mocks.subscribe.mock.invocationCallOrder[0]).toBeLessThan(mocks.request.mock.invocationCallOrder[initialRead])
  })

  it('ignores an unavailable initial snapshot', async () => {
    mocks.request.mockImplementation(async () => {})
    render(<UpdateProvider><span>Application</span></UpdateProvider>)

    await waitFor(() => expect(mocks.request).toHaveBeenCalledWith('update.get_state', {}))
    expect(screen.getByText('Application')).toBeInTheDocument()
  })

  it('shows one ready toast per version and opens the dialog from its action', async () => {
    render(<UpdateProvider><span>Application</span></UpdateProvider>)
    await waitFor(() => expect(mocks.toast).toHaveBeenCalledTimes(1))

    act(() => {
      publish?.({ ...ready, revision: 2 })
      publish?.({ ...ready, revision: 3 })
    })
    expect(mocks.toast).toHaveBeenCalledTimes(1)
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()

    const options = mocks.toast.mock.calls[0][1]
    act(() => options.action.onClick())
    expect(await screen.findByRole('dialog')).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Notes' })).toBeInTheDocument()
  })

  it('keeps background errors quiet', async () => {
    mocks.request.mockResolvedValue({
      revision: 1,
      snapshot: { status: 'idle', channel: 'stable', currentVersion: '0.2.0' },
    })
    render(<UpdateProvider><span>Application</span></UpdateProvider>)
    await waitFor(() => expect(mocks.request).toHaveBeenCalled())

    act(() => publish?.({
      revision: 2,
      snapshot: {
        status: 'error',
        channel: 'stable',
        currentVersion: '0.2.0',
        reason: 'periodic',
        message: 'Feed unavailable',
      },
    }))

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(mocks.toast).not.toHaveBeenCalled()
  })

  it('exposes channel, check, view, and restart-only-when-ready commands', async () => {
    const { result } = renderHook(() => useUpdateCommands(), { wrapper })
    await waitFor(() => expect(result.current.some(command => command.id === 'update-install-restart')).toBe(true))

    expect(result.current.map(command => command.label)).toEqual([
      'Check for Updates',
      'Timeline plugin',
      'Update Channel: Stable',
      'Update Channel: Canary',
      'View Update',
      'Restart and Install Update',
    ])
    expect(result.current.find(command => command.id === 'update-channel-canary')?.icon).toBeDefined()
    expect(result.current.find(command => command.id === 'update-channel-stable')?.icon).toBeUndefined()

    mocks.request.mockImplementation(async (wire: string) => {
      if (wire === 'update.set_channel') {
        return {
          revision: 2,
          snapshot: { status: 'upToDate', channel: 'stable', currentVersion: '0.2.0', checkedAt: 'now' },
        }
      }
      return { ...ready, revision: 3 }
    })

    await act(async () => result.current.find(command => command.id === 'update-channel-stable')?.action())
    await waitFor(() => expect(mocks.request).toHaveBeenCalledWith('update.set_channel', { channel: 'stable' }))
    await waitFor(() => expect(result.current.some(command => command.id === 'update-install-restart')).toBe(false))
    expect(result.current.some(command => command.id === 'update-view')).toBe(false)

    await act(async () => result.current.find(command => command.id === 'update-check')?.action())
    expect(mocks.request).toHaveBeenCalledWith('update.check', {})
  })

  it('opens the ready confirmation and installs only from the dialog action', async () => {
    const user = userEvent.setup()
    const { result } = renderHook(() => useUpdateCommands(), { wrapper })
    await waitFor(() => expect(result.current.some(command => command.id === 'update-install-restart')).toBe(true))

    await act(async () => result.current.find(command => command.id === 'update-install-restart')?.action())
    expect(await screen.findByRole('dialog')).toBeInTheDocument()
    expect(mocks.request).not.toHaveBeenCalledWith('update.install_and_restart', {})

    await user.click(screen.getByRole('button', { name: 'Restart and Install Update' }))
    expect(mocks.request).toHaveBeenCalledWith('update.install_and_restart', {})
    expect(mocks.request.mock.calls.filter(([wire]) => wire === 'update.install_and_restart')).toHaveLength(1)
  })
})
