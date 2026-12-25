import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  __emitForTests,
  __listenerCountForTests,
  __resetListenersForTests,
} from '@tauri-apps/api/event'
import {
  act,
  renderHook,
  screen,
  waitFor,
} from '@testing-library/react'
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
} from 'vitest'

import { renderWithProviders } from '../../tests/test/render-with-providers'
import {
  SETTINGS_QUERY_KEY,
  useAppSettings,
  useUpdateSettings,
} from '@/hooks/use-app-settings'
import { defaultResolvedSettings, registerMockSettings } from '@/lib/mock-settings'
import { __setTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'

function createWrapper(client = new QueryClient({ defaultOptions: { queries: { retry: false } } })) {
  return function wrapper({ children }: { children: React.ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>
  }
}

function Demo() {
  const settings = useAppSettings()
  const update = useUpdateSettings()
  return (
    <div>
      <span data-testid="claude">{settings.data ? String(settings.data.providers.claude!.value) : 'loading'}</span>
      <span data-testid="source">{settings.data?.providers.claude!.source}</span>
      <span data-testid="menubar-view">{settings.data?.menubarView.value}</span>
      <span data-testid="menubar-view-source">{settings.data?.menubarView.source}</span>
      <button onClick={() => update({ quota: { providers: { claude: { enabled: true } } } })}>enable</button>
      <button onClick={() => update({ menubar: { view: 'heatmap' } })}>use heatmap</button>
    </div>
  )
}

describe('useAppSettings', () => {
  beforeEach(() => {
    __setTransportForTests('mock')
    registerMockSettings()
  })
  afterEach(() => {
    resetMock()
    __resetListenersForTests()
  })

  it('reconciles changes missed between the initial read and subscription', async () => {
    const after = { ...defaultResolvedSettings(), assistantKeyDisplay: 'hhkb' as const }
    setMockHandler('settings.get', async () =>
      __listenerCountForTests('settings:changed') ? after : defaultResolvedSettings())
    const { result } = renderHook(useAppSettings, { wrapper: createWrapper() })
    await waitFor(() => expect(result.current.data).toEqual(after))
  })

  it('preserves the new keyboard display when an old settings read completes', async () => {
    const old = defaultResolvedSettings()
    let finish!: (settings: typeof old) => void
    const read = new Promise<typeof old>((resolve) => {
      finish = resolve
    })
    setMockHandler('settings.get', () => read)
    const client = new QueryClient()
    const { result } = renderHook(useAppSettings, { wrapper: createWrapper(client) })
    await waitFor(() => expect(__listenerCountForTests('settings:changed')).toBe(1))
    const latest = { ...old, assistantKeyDisplay: 'keycaps' }
    act(() => __emitForTests('settings:changed', latest))
    await waitFor(() => expect(result.current.data).toEqual(latest))
    await act(async () => finish(old))
    expect(client.getQueryData(SETTINGS_QUERY_KEY)).toEqual(latest)
  })

  it('returns defaults from settings.get', async () => {
    const { result } = renderHook(() => useAppSettings(), { wrapper: createWrapper() })
    await waitFor(() => expect(result.current.isSuccess).toBe(true))
    expect(result.current.data?.providers.claude!.value).toBe(false)
    expect(result.current.data?.providers.antigravity!.value).toBe(false)
    expect(result.current.data?.providers.codex!.value).toBe(true)
    expect(result.current.data?.quotaPollSecs.value).toBe(300)
    expect(result.current.data?.themeId.value).toBe('phosphor')
    expect(result.current.data?.quotaEnabled.value).toBe(true)
    expect(result.current.data?.menubarView.value).toBe('area')
  })

  it('useUpdateSettings merges patch and updates cache', async () => {
    renderWithProviders(<Demo />)
    await waitFor(() => expect(screen.getByTestId('claude')).toHaveTextContent('false'))
    screen.getByRole('button', { name: 'enable' }).click()
    await waitFor(() => expect(screen.getByTestId('claude')).toHaveTextContent('true'))
    expect(screen.getByTestId('source')).toHaveTextContent('settings')
    screen.getByRole('button', { name: 'use heatmap' }).click()
    await waitFor(() => expect(screen.getByTestId('menubar-view')).toHaveTextContent('heatmap'))
    expect(screen.getByTestId('menubar-view-source')).toHaveTextContent('settings')
  })
})
