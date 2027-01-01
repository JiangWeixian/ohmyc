import {
  act,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { StrictMode } from 'react'
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
} from 'vitest'

import { __setTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'
import { UpdateProvider } from '@/update/update-provider'
import { useUpdateCommands } from '@/update/use-update-commands'

import type {
  CommandMap,
  TimelineHost,
  TimelineInstallation,
} from '@/ipc'

type Command = CommandMap['update.timeline']['args']

function installation(host: TimelineHost, values: Partial<TimelineInstallation> = {}): TimelineInstallation {
  return {
    host,
    state: 'eligible',
    managed: false,
    pinned: false,
    path: `/plugins/${host}`,
    current: '2.0.0',
    target: '2.3.0',
    message: 'User plugins',
    identity: `original-${host}`,
    ...values,
  }
}

function Updates() {
  const command = useUpdateCommands().find(item => item.category === 'Updates' && item.label === 'Timeline plugin')!
  return <button onClick={command.action}>{command.label}</button>
}

function renderUpdates(handler: (command: Command) => Promise<TimelineInstallation>) {
  const commands: Command[] = []
  setMockHandler('update.timeline', async (command) => {
    commands.push(command)
    return handler(command)
  })
  render(
    <StrictMode>
      <UpdateProvider>
        <Updates />
      </UpdateProvider>
    </StrictMode>,
  )
  return { user: userEvent.setup(), commands }
}

describe('Timeline plugin updates', () => {
  beforeEach(() => __setTransportForTests('mock'))
  afterEach(resetMock)

  it('checks just the three supported hosts and sends the selected identities independently', async () => {
    const { user, commands } = renderUpdates(async ({ host, action }) => {
      if (action.action === 'manage') {
        if (host === 'codex') {
          throw new Error('Marketplace changed.')
        }
        return installation(host, { managed: true, state: 'installed', current: '2.3.0', identity: null })
      }
      return installation(host)
    })
    const dialog = within(await screen.findByRole('dialog', { name: 'Timeline plugin' }))
    expect(commands).toEqual(['codex', 'opencode', 'antigravity'].map(host => ({ host, action: { action: 'check' } })))
    expect(dialog.getByText(/local OhMyC marketplace/)).toBeInTheDocument()
    expect(dialog.getByText(/verified local package/)).toBeInTheDocument()
    expect(dialog.getByText('/plugins/antigravity')).toBeInTheDocument()
    expect(dialog.getAllByText(/Current 2.0.0 · Target 2.3.0/)).toHaveLength(3)
    const manage = dialog.getByRole('button', { name: 'Manage selected' })
    expect(manage).toBeDisabled()
    await user.click(dialog.getByRole('checkbox', { name: 'Codex' }))
    await user.click(dialog.getByRole('checkbox', { name: 'Antigravity Desktop' }))
    await user.click(manage)
    expect(await dialog.findByRole('alert')).toHaveTextContent('Marketplace changed.')
    expect(dialog.getByText('Installed')).toBeInTheDocument()
    expect(commands.slice(3)).toEqual([
      { host: 'codex', action: { action: 'manage', identity: 'original-codex' } },
      { host: 'antigravity', action: { action: 'manage', identity: 'original-antigravity' } },
    ])
  })

  it('keeps an exact npm pin until the user explicitly selects that installation and confirms', async () => {
    const { user, commands } = renderUpdates(async ({ host, action }) => {
      if (host !== 'opencode') {
        return installation(host, { state: 'unavailable', identity: null })
      }
      if (action.action === 'manage') {
        return installation(host, { state: 'installed', managed: true, current: '2.3.0', identity: null })
      }
      return installation(host, { pinned: true, state: action.action === 'keepManual' ? 'manual' : 'eligible' })
    })
    const row = within(await screen.findByRole('region', { name: 'OpenCode' }))
    const checkbox = row.getByRole('checkbox', { name: 'OpenCode' })
    const manage = screen.getByRole('button', { name: 'Manage selected' })
    expect(row.getByText('Pinned 2.0.0 · Target 2.3.0')).toBeInTheDocument()
    expect(checkbox).toHaveAccessibleDescription(/replaces this npm pin.*updates with OhMyC/)
    expect(checkbox).not.toBeChecked()
    expect(manage).toBeDisabled()
    await user.click(row.getByRole('button', { name: 'Keep manual' }))
    expect(await row.findByText('Manual')).toBeInTheDocument()
    expect(checkbox).not.toBeChecked()
    await user.click(checkbox)
    expect(commands.every(command => command.action.action !== 'manage')).toBe(true)
    await user.click(manage)
    expect(await row.findByText('Installed')).toBeInTheDocument()
    expect(row.getByText('Current 2.3.0')).toBeInTheDocument()
    expect(row.queryByText(/npm pin/)).toBeNull()
    expect(commands.slice(3)).toEqual([
      { host: 'opencode', action: { action: 'keepManual', identity: 'original-opencode' } },
      { host: 'opencode', action: { action: 'manage', identity: 'original-opencode' } },
    ])
  })

  it('dismisses without writing, clears the selection and remembers an explicit decline', async () => {
    const { user, commands } = renderUpdates(async ({ host, action }) => installation(host, {
      state: action.action === 'keepManual' ? 'manual' : 'eligible',
    }))
    await user.click(await screen.findByRole('checkbox', { name: 'OpenCode' }))
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(commands.every(command => command.action.action === 'check')).toBe(true)
    await user.click(screen.getByRole('button', { name: 'Timeline plugin' }))
    expect(await screen.findByRole('checkbox', { name: 'OpenCode' })).not.toBeChecked()
    const row = within(screen.getByRole('region', { name: 'OpenCode' }))
    await user.click(row.getByRole('button', { name: 'Keep manual' }))
    expect(await row.findByText('Manual')).toBeInTheDocument()
    expect(commands.at(-1)).toEqual({ host: 'opencode', action: { action: 'keepManual', identity: 'original-opencode' } })
  })

  it('reopens offline without an app update, stops queued work and offers restore without re-enabling management', async () => {
    const { user, commands } = renderUpdates(async ({ host, action }) => {
      if (host !== 'codex') {
        return installation(host, { state: 'unavailable', identity: null, message: 'No verified package.' })
      }
      if (action.action === 'stop') {
        return installation(host, { state: 'restore', identity: null, message: 'The Codex marketplace is missing.' })
      }
      if (action.action === 'restore') {
        return installation(host, { state: 'manual', identity: null, message: 'Restored. Automatic updates are off.' })
      }
      return installation(host, { state: 'waiting', managed: true, identity: null })
    })
    await waitFor(() => expect(commands).toHaveLength(3))
    expect(screen.queryByRole('dialog')).toBeNull()
    await user.click(screen.getByRole('button', { name: 'Timeline plugin' }))
    expect(screen.queryAllByRole('checkbox')).toHaveLength(0)
    await user.click(await screen.findByRole('button', { name: 'Stop managing' }))
    expect(await screen.findByText('The Codex marketplace is missing.')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'Restore previous installation' }))
    expect(await screen.findByText('Restored. Automatic updates are off.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Stop managing' })).toBeNull()
    expect(commands.filter(command => command.action.action !== 'check')).toEqual([
      { host: 'codex', action: { action: 'stop' } },
      { host: 'codex', action: { action: 'restore' } },
    ])
  })

  it('ignores late installation results after Stop managing', async () => {
    let finish!: (value: TimelineInstallation) => void
    const installing = new Promise<TimelineInstallation>((resolve) => {
      finish = resolve
    })
    const { user } = renderUpdates(async ({ host, action }) => {
      if (action.action === 'manage') {
        return installing
      }
      return installation(host, { state: action.action === 'stop' ? 'manual' : 'eligible' })
    })
    await user.click(await screen.findByRole('checkbox', { name: 'Codex' }))
    await user.click(screen.getByRole('button', { name: 'Manage selected' }))
    await user.click(await screen.findByRole('button', { name: 'Stop managing' }))
    expect(await screen.findByText('Manual')).toBeInTheDocument()
    await act(async () => finish(installation('codex', { state: 'installed', managed: true, identity: null })))
    expect(screen.getByText('Manual')).toBeInTheDocument()
    expect(screen.queryByText('Installed')).toBeNull()
  })

  it('retries a paused installation without changing the remaining manual copies', async () => {
    const { user } = renderUpdates(async ({ host, action }) => host === 'antigravity'
      ? installation(host, { state: action.action === 'retry' ? 'active' : 'paused', managed: true, identity: null })
      : installation(host, { state: 'manual' }))
    await user.click(screen.getByRole('button', { name: 'Timeline plugin' }))
    await user.click(await screen.findByRole('button', { name: 'Retry' }))
    expect(await screen.findByText('Active')).toBeInTheDocument()
    expect(screen.getAllByText('Manual')).toHaveLength(2)
  })
})
