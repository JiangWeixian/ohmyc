import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import {
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { UpdateDialog } from '@/update/update-dialog'

import type { UpdateSnapshot } from '@/update/update-state'

function renderDialog(snapshot: UpdateSnapshot, overrides: Partial<Parameters<typeof UpdateDialog>[0]> = {}) {
  const properties = {
    open: true,
    snapshot,
    commandError: null,
    onOpenChange: vi.fn(),
    onCheck: vi.fn(),
    onSetChannel: vi.fn(),
    onInstall: vi.fn(),
    ...overrides,
  }
  render(<UpdateDialog {...properties} />)
  return properties
}

const release = { version: '0.2.1', notes: '## Fixed\n\n- **Verified downloads**' }

describe('UpdateDialog', () => {
  it('renders Markdown notes and installs only after the explicit restart action', async () => {
    const user = userEvent.setup()
    const properties = renderDialog({ status: 'ready', channel: 'stable', currentVersion: '0.2.0', release })

    expect(screen.getByRole('heading', { name: 'Fixed' })).toBeInTheDocument()
    expect(screen.getByText('Verified downloads')).toBeInTheDocument()
    expect(properties.onInstall).not.toHaveBeenCalled()

    await user.click(screen.getByRole('button', { name: 'Later' }))
    expect(properties.onOpenChange).toHaveBeenCalledWith(false)
    expect(properties.onInstall).not.toHaveBeenCalled()

    await user.click(screen.getByRole('button', { name: 'Restart and Install Update' }))
    expect(properties.onInstall).toHaveBeenCalledTimes(1)
  })

  it('shows determinate progress and no installation action while downloading', () => {
    renderDialog({
      status: 'downloading',
      channel: 'stable',
      currentVersion: '0.2.0',
      release,
      progress: { downloadedBytes: 512, totalBytes: 1024 },
    })

    const progress = screen.getByLabelText('Download progress')
    expect(progress).toHaveAttribute('value', '512')
    expect(progress).toHaveAttribute('max', '1024')
    expect(screen.getByText('512 B of 1.0 KB')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Restart and Install Update' })).not.toBeInTheDocument()
  })

  it('keeps unknown totals indeterminate', () => {
    renderDialog({
      status: 'downloading',
      channel: 'canary',
      currentVersion: '0.2.0',
      release,
      progress: { downloadedBytes: 512 },
    })

    const progress = screen.getByLabelText('Download progress')
    expect(progress).not.toHaveAttribute('value')
    expect(screen.getByText('512 B downloaded')).toBeInTheDocument()
  })

  it('shows manual errors and retries the check without installing', async () => {
    const user = userEvent.setup()
    const properties = renderDialog({
      status: 'error',
      channel: 'stable',
      currentVersion: '0.2.0',
      reason: 'manual',
      message: 'Network unavailable',
    })

    expect(screen.getByRole('alert')).toHaveTextContent('Network unavailable')
    await user.click(screen.getByRole('button', { name: 'Retry' }))
    expect(properties.onCheck).toHaveBeenCalledTimes(1)
    expect(properties.onInstall).not.toHaveBeenCalled()
  })

  it('accepts stable and canary channels but ignores invalid DOM values', async () => {
    const user = userEvent.setup()
    const properties = renderDialog({ status: 'upToDate', channel: 'stable', currentVersion: '0.2.0', checkedAt: 'now' })
    const select = screen.getByLabelText('Update channel')

    expect(screen.getByText('No newer Stable release.')).toBeInTheDocument()
    await user.selectOptions(select, 'canary')
    expect(properties.onSetChannel).toHaveBeenLastCalledWith('canary')
    await user.selectOptions(select, 'stable')
    expect(properties.onSetChannel).toHaveBeenLastCalledWith('stable')

    const invalidOption = document.createElement('option')
    invalidOption.value = 'nightly'
    invalidOption.textContent = 'Nightly'
    select.append(invalidOption)
    await user.selectOptions(select, 'nightly')
    expect(properties.onSetChannel).toHaveBeenCalledTimes(2)
    expect(properties.onSetChannel).not.toHaveBeenCalledWith('nightly')
    expect(properties.onInstall).not.toHaveBeenCalled()
  })

  it('disables installation controls during installation', () => {
    renderDialog({ status: 'installing', channel: 'stable', currentVersion: '0.2.0', release })

    expect(screen.getByText('Installing OhMyC 0.2.1.')).toBeInTheDocument()
    expect(screen.getByLabelText('Update channel')).toBeDisabled()
    expect(screen.queryByRole('button', { name: 'Restart and Install Update' })).not.toBeInTheDocument()
  })
})
