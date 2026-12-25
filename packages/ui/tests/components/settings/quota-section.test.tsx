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
import { QuotaSection } from '@/components/settings/quota-section'
import {
  defaultResolvedSettings,
  mergeSettingsPatch,
  registerMockSettings,
} from '@/lib/mock-settings'
import { __setTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'

import type { SettingsPatch } from '@/hooks/use-app-settings'

// Keep jsdom's selector engine away from third-party icon markup.
vi.mock('@/components/settings/provider-glyph', () => ({ ProviderGlyph: () => null }))

describe('QuotaSection', () => {
  beforeEach(() => {
    __setTransportForTests('mock')
    registerMockSettings()
    setMockHandler('quota.list', async () => [])
  })
  afterEach(() => {
    resetMock()
  })

  it('renders Antigravity and sends its opt-in patch when toggled', async () => {
    let patch: SettingsPatch | undefined
    let state = defaultResolvedSettings()
    setMockHandler('settings.get', async () => state)
    setMockHandler('settings.set', async (args) => {
      patch = (args as { patch: SettingsPatch }).patch
      state = mergeSettingsPatch(state, patch)
      return state
    })
    renderWithProviders(<QuotaSection />)

    const card = await screen.findByRole('button', { name: /Antigravity/ })
    expect(card).toHaveAttribute('aria-pressed', 'false')
    fireEvent.click(card)

    await waitFor(() => expect(card).toHaveAttribute('aria-pressed', 'true'))
    expect(patch).toEqual({ quota: { providers: { antigravity: { enabled: true } } } })
  })
})
