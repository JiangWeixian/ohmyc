import {
  fireEvent,
  screen,
  waitFor,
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
import { AssistantPanelSwitch } from '@/components/settings/assistant-panel-switch'
import {
  defaultResolvedSettings,
  mergeSettingsPatch,
  registerMockSettings,
} from '@/lib/mock-settings'
import { __setTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'

import type { SettingsPatch } from '@/hooks/use-app-settings'

function setUserAgent(value: string) {
  vi.spyOn(globalThis.navigator, 'userAgent', 'get').mockReturnValue(value)
}

describe('AssistantPanelSwitch', () => {
  beforeEach(() => {
    __setTransportForTests('mock')
    registerMockSettings()
  })
  afterEach(() => {
    resetMock()
    vi.restoreAllMocks()
  })

  it('is off by default and writes the opt-in patch on macOS', async () => {
    setUserAgent('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')
    let patch: SettingsPatch | undefined
    let state = defaultResolvedSettings()
    setMockHandler('settings.get', async () => state)
    setMockHandler('settings.set', async (args) => {
      patch = (args as { patch: SettingsPatch }).patch
      state = mergeSettingsPatch(state, patch)
      return state
    })
    renderWithProviders(<AssistantPanelSwitch />)

    const toggle = await screen.findByRole('switch', { name: 'Show the assistant panel' })
    expect(toggle).toHaveAttribute('aria-checked', 'false')
    fireEvent.click(toggle)
    await waitFor(() => expect(toggle).toHaveAttribute('aria-checked', 'true'))
    expect(patch).toEqual({ assistant: { enabled: true } })
  })

  it('shows key feedback choices only with a panel and saves each mode independently', async () => {
    setUserAgent('Macintosh')
    renderWithProviders(<AssistantPanelSwitch />)
    const panel = await screen.findByRole('switch', { name: 'Show the assistant panel' })
    expect(screen.queryByRole('group', { name: 'Key display' })).toBeNull()
    fireEvent.click(panel)
    expect(await screen.findByRole('button', { name: 'Off' })).toHaveAttribute('aria-pressed', 'true')
    for (const name of ['Keycaps', 'Caption', 'HHKB', 'Off']) {
      const button = screen.getByRole('button', { name })
      fireEvent.click(button)
      await waitFor(() => expect(button).toHaveAttribute('aria-pressed', 'true'))
      expect(panel).toHaveAttribute('aria-checked', 'true')
      expect(!!screen.queryByRole('textbox', { name: 'Try key display' })).toBe(name !== 'Off')
    }
  })

  it('keeps global keys opt-in and clears consent when feedback is disabled', async () => {
    setUserAgent('Macintosh')
    renderWithProviders(<AssistantPanelSwitch />)
    fireEvent.click(await screen.findByRole('switch', { name: 'Show the assistant panel' }))
    expect(screen.queryByRole('switch', { name: 'Global key display' })).toBeNull()
    fireEvent.click(await screen.findByRole('button', { name: 'HHKB' }))
    const toggle = await screen.findByRole('switch', { name: 'Global key display' })
    expect(toggle).toHaveAttribute('aria-checked', 'false')
    fireEvent.click(toggle)
    await waitFor(() => expect(toggle).toHaveAttribute('aria-checked', 'true'))
    fireEvent.click(screen.getByRole('button', { name: 'Off' }))
    await waitFor(() => expect(toggle).not.toBeInTheDocument())
    fireEvent.click(screen.getByRole('button', { name: 'Caption' }))
    expect(await screen.findByRole('switch', { name: 'Global key display' })).toHaveAttribute('aria-checked', 'false')
  })

  it('explains denied permission without switching away from local keys', async () => {
    setUserAgent('Macintosh')
    const settings = defaultResolvedSettings()
    settings.assistantEnabled = { value: true, source: 'settings', envVar: null }
    settings.assistantKeyDisplay = 'hhkb'
    setMockHandler('settings.get', async () => settings)
    setMockHandler('settings.set', async () => {
      throw Object.assign(new Error('Permission denied'), { code: 'Validation', detail: 'Input Monitoring permission required' })
    })
    renderWithProviders(<AssistantPanelSwitch />)
    const toggle = await screen.findByRole('switch', { name: 'Global key display' })
    fireEvent.click(toggle)
    expect(await screen.findByRole('alert')).toHaveTextContent('Input Monitoring')
    expect(toggle).toHaveAttribute('aria-checked', 'false')
    expect(screen.getByRole('button', { name: 'HHKB' })).toHaveAttribute('aria-pressed', 'true')
  })

  it('is locked when an environment variable decides the value', async () => {
    setUserAgent('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')
    const settings = defaultResolvedSettings()
    settings.assistantEnabled = { value: true, source: 'env', envVar: 'OHMYC_ASSISTANT_ENABLED' }
    setMockHandler('settings.get', async () => settings)
    renderWithProviders(<AssistantPanelSwitch />)

    expect(await screen.findByRole('switch', { name: 'Show the assistant panel' })).toBeDisabled()
    expect(screen.getByText('OHMYC_ASSISTANT_ENABLED')).toBeInTheDocument()
  })

  it('is hidden where the panel does not exist', async () => {
    setUserAgent('Mozilla/5.0 (Windows NT 10.0; Win64; x64)')
    const { container } = renderWithProviders(<AssistantPanelSwitch />)
    await waitFor(() => expect(container).toBeEmptyDOMElement())
    expect(screen.queryByRole('switch')).toBeNull()
  })
})
