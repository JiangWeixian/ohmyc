import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@testing-library/react'
import {
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { MenubarPage } from '@/components/menubar/menubar-page'
import { defaultResolvedSettings, registerMockSettings } from '@/lib/mock-settings'
import { __setTransportForTests, resetTransportForTests } from '@/lib/transport'
import { resetMock, setMockHandler } from '@/lib/transport/mock'

import type { MenubarView } from '@/hooks/use-app-settings'
import type { ReactNode } from 'react'

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(async () => {}),
}))

function setupTimelineMock() {
  setMockHandler('timeline.status', async () => ({ session_count: 5, usage_mode: 'session', usage_incomplete: 0, last_sync_at: null }))
  setMockHandler('timeline.summary', async () => ({ tokens: 15_000, sessions: 4 }))
  setMockHandler('timeline.heatmap', async (args) => {
    const { metric } = args as { metric: string }
    if (metric === 'tokens') {
      return {
        data: [
          { date: '2026-05-22', value: 10_000 },
          { date: '2026-05-21', value: 5000 },
        ],
      }
    }
    return {
      data: [
        { date: '2026-05-22', value: 3 },
        { date: '2026-05-21', value: 2 },
      ],
    }
  })
}

function setMenubarView(view: MenubarView) {
  const settings = defaultResolvedSettings()
  settings.menubarView = { value: view, source: 'settings', envVar: null }
  setMockHandler('settings.get', async () => settings)
}

function wrapper({ children }: { children: ReactNode }) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return <QueryClientProvider client={client}>{children}</QueryClientProvider>
}

beforeAll(() => {
  // Recharts skips SVG emission when container dims are 0×0 in jsdom.
  // Mock getBoundingClientRect so Tremor's Recharts internals can render.
  const originalGetBCR = Element.prototype.getBoundingClientRect
  Element.prototype.getBoundingClientRect = function () {
    return { x: 0, y: 0, width: 400, height: 200, top: 0, left: 0, right: 400, bottom: 200, toJSON: () => ({}) } as DOMRect
  }
  return () => {
    Element.prototype.getBoundingClientRect = originalGetBCR
  }
})

beforeEach(() => {
  __setTransportForTests('mock')
  registerMockSettings()
  setupTimelineMock()
  // The activity surface only renders when setup is ready.
  setMockHandler('setup.status', async () => ({ state: 'ready' }))
})

afterEach(() => {
  resetMock()
  resetTransportForTests()
})

describe('MenubarPage', () => {
  it('renders the ACTIVITY mono title in the header', async () => {
    render(<MenubarPage />, { wrapper })
    const title = await screen.findByText(/^Activity$/i)
    expect(title).toBeInTheDocument()
    expect(title.tagName.toLowerCase()).toBe('span')
  })

  it('keeps the ACTIVITY title when heatmap is resolved from settings', async () => {
    setMenubarView('heatmap')
    render(<MenubarPage />, { wrapper })
    expect(await screen.findByText(/^Activity$/i)).toBeInTheDocument()
    expect(screen.queryByRole('tab', { name: /heatmap view/i })).not.toBeInTheDocument()
  })

  it('renders the DualLineChart in line view (Recharts wrapper present)', async () => {
    const { container } = render(<MenubarPage />, { wrapper })
    // Activity is static JSX (renders before data); the waitFor below is what
    // actually gates on Recharts mounting once query data arrives.
    await screen.findByText(/^Activity$/i)
    await waitFor(() => expect(container.querySelector('.recharts-wrapper')).toBeInTheDocument())
  })

  it('does not render the Recharts wrapper in heatmap view', async () => {
    setMenubarView('heatmap')
    const { container } = render(<MenubarPage />, { wrapper })
    await waitFor(() => expect(container.querySelector('[data-layout="heatmap"]')).toBeInTheDocument())
    expect(container.querySelector('.recharts-wrapper')).not.toBeInTheDocument()
  })

  it('does not clip the heatmap hover tooltip inside the chart slot', async () => {
    setMenubarView('heatmap')
    const { container } = render(<MenubarPage />, { wrapper })
    await waitFor(() => expect(container.querySelector('[data-layout="heatmap"]')).toBeInTheDocument())

    // Hover the first (top-left) cell — for top-row cells the tooltip extends
    // ABOVE the heatmap wrap, overlapping the header region of the popover.
    const cell = container.querySelector('[data-heat-cell]')
    expect(cell).toBeInTheDocument()
    fireEvent.mouseEnter(cell!)

    const tooltipInner = await screen.findByText(/sessions ·/)
    const tooltip = tooltipInner.parentElement!

    // The tooltip must have an unclipped path up to the popover root: any
    // intermediate ancestor with overflow-hidden (e.g. the chart slot) cuts
    // it off at the slot's top edge. The popover root itself may clip — the
    // header + padding above the chart provide enough headroom there.
    let el = tooltip.parentElement
    while (el && !Object.hasOwn(el.dataset, 'menubarPage')) {
      expect(el.className).not.toMatch(/overflow-hidden/)
      el = el.parentElement
    }
  })

  it('renders the footer with peak-day eyebrow and Open OhMyC link on one row', async () => {
    render(<MenubarPage />, { wrapper })
    // New footer: `peak {DOW MMM D}` (mono uppercase micro) on the left,
    // Open OhMyC link on the right. Peak token value + session count moved
    // into the KPI row (covered by the "three KPI cells" test).
    const footer = await screen.findByText(content => /^peak\s/.test(content))
    // Footer no longer carries the tokens or session-count strings:
    expect(footer.textContent).not.toMatch(/sessions/i)
    expect(footer.textContent).not.toMatch(/10k/)
  })

  it('renders an Open OhMyC button that invokes open_main_window then hide_popover', async () => {
    const { invoke } = await import('@tauri-apps/api/core')
    ;(invoke as ReturnType<typeof vi.fn>).mockClear()

    const { findByRole } = render(<MenubarPage />, { wrapper })
    const button = await findByRole('button', { name: /open ohmyc/i })

    fireEvent.click(button)

    await waitFor(() => {
      const calls = (invoke as ReturnType<typeof vi.fn>).mock.calls.map(c => c[0])
      expect(calls).toEqual(['open_main_window', 'hide_popover'])
    })
  })

  it('renders zeroed KPIs and the no-activity footer when there is no data', async () => {
    setMockHandler('timeline.heatmap', async () => ({ data: [] }))
    render(<MenubarPage />, { wrapper })

    expect(await screen.findByText(/^no activity yet$/i)).toBeInTheDocument()
    // Peak cell falls back to an em dash; Tokens and Sessions sum to 0.
    await waitFor(() => expect(document.querySelector('[data-kpi="tokens"]')).toHaveTextContent('0'))
    await waitFor(() => expect(document.querySelector('[data-kpi="sessions"]')).toHaveTextContent('0'))
    expect(document.querySelector('[data-kpi="peak"]')).toHaveTextContent('—')
  })

  it('renders the three KPI cells with mono labels and values', async () => {
    render(<MenubarPage />, { wrapper })

    // Tokens sum: 10000 + 5000 = 15000 → "15k"
    expect(await screen.findByText(/^15k$/i)).toBeInTheDocument()
    expect(await screen.findByText(/^Tokens$/i)).toBeInTheDocument()

    // Sessions sum: 3 + 2 = 5
    expect(await screen.findByText(/^5$/)).toBeInTheDocument()
    expect(await screen.findByText(/^Sessions$/i)).toBeInTheDocument()

    // Peak day token value: max(10000, 5000) = 10000 → "10k"
    // The Recharts chart may also render "10k" as a tspan axis label; ensure
    // at least one matching element is the KPI <span> (not an SVG tspan).
    const peakValueEls = await screen.findAllByText(/^10k$/i)
    const hasSpan = peakValueEls.some(el => el.tagName.toLowerCase() === 'span')
    expect(hasSpan).toBe(true)
    expect(await screen.findByText(/^Peak$/i)).toBeInTheDocument()
  })
})

describe('MenubarPage (setup gate)', () => {
  it('renders the compact onboarding state when the store is missing', async () => {
    setMockHandler('setup.status', async () => ({ state: 'missing_store' }))
    render(<MenubarPage />, { wrapper })
    expect(await screen.findByText('Monitor not connected')).toBeInTheDocument()
    // The activity Surface (view switch / chart) must not render.
    expect(screen.queryByRole('tab', { name: /heatmap view/i })).not.toBeInTheDocument()
  })

  it('renders the unreadable-store status line', async () => {
    setMockHandler('setup.status', async () => ({ state: 'unreadable_store' }))
    render(<MenubarPage />, { wrapper })
    expect(
      await screen.findByText('Local monitor store exists but could not be opened.'),
    ).toBeInTheDocument()
  })

  it('renders the normal activity surface when ready', async () => {
    setMockHandler('setup.status', async () => ({ state: 'ready' }))
    render(<MenubarPage />, { wrapper })
    expect(await screen.findByText(/^Activity$/i)).toBeInTheDocument()
    expect(screen.queryByText('Monitor not connected')).not.toBeInTheDocument()
  })

  it('renders nothing while readiness is loading', () => {
    // Handler never resolves → query stays pending.
    setMockHandler('setup.status', async () => {
      await new Promise(() => {})
      return { state: 'ready' }
    })
    const { container } = render(<MenubarPage />, { wrapper })
    expect(screen.queryByText('Monitor not connected')).not.toBeInTheDocument()
    expect(screen.queryByText(/^Activity$/i)).not.toBeInTheDocument()
    expect(container.querySelector('.menubar-popover')).not.toBeInTheDocument()
  })
})

describe.each(['area', 'bars', 'heatmap'] as const)('MenubarPage %s event sessions', (view) => {
  it('uses event sessions in chart tooltips and creation counts in the 16-week total', async () => {
    const today = new Date()
    const date = [today.getFullYear(), String(today.getMonth() + 1).padStart(2, '0'), String(today.getDate()).padStart(2, '0')].join('-')
    setMockHandler('timeline.status', async () => ({ session_count: 5, usage_mode: 'events', usage_incomplete: 1, last_sync_at: null }))
    setMockHandler('timeline.heatmap', async args => ({
      data: [{ date, value: ({ tokens: 15_000, sessions: 5, event_sessions: 2 } as Record<string, number>)[(args as { metric: string }).metric] }],
    }))
    setMenubarView(view)
    const { container } = render(<MenubarPage />, { wrapper })
    await waitFor(() => expect(document.querySelector('[data-kpi="sessions"]')).toHaveTextContent('5'))
    if (view === 'heatmap') {
      fireEvent.mouseEnter(container.querySelectorAll('[data-heat-cell]')[111])
    } else {
      fireEvent.focus(container.querySelector('.recharts-surface')!)
    }
    expect(await screen.findByText('2 sessions · 15K tokens')).toBeInTheDocument()
    expect(document.querySelector('[data-kpi="sessions"]')).toHaveTextContent('5')
  })
})

it('keeps Sessions visible when token queries fail', async () => {
  setMockHandler('timeline.heatmap', async (args) => {
    if ((args as { metric: string }).metric === 'tokens') {
      throw new Error('database disk image is malformed')
    }
    return { data: [{ date: '2026-05-22', value: 7182 }] }
  })
  setMenubarView('heatmap')
  render(<MenubarPage />, { wrapper })
  await waitFor(() => expect(document.querySelector('[data-kpi="sessions"]')).toHaveTextContent('7,182'))
  await waitFor(() => expect(document.querySelector('[data-kpi="tokens"]')).toHaveTextContent('—'))
  fireEvent.mouseEnter(document.querySelector('[data-heat-cell]')!)
  expect(await screen.findByText(/sessions · — tokens/)).toBeInTheDocument()
})

describe.each(['area', 'bars', 'heatmap'] as const)('MenubarPage %s tooltip availability', (view) => {
  it.each(['initial', 'refetch'] as const)('shows unavailable sessions on %s query failure without hiding tokens or the creation total', async (failure) => {
    const today = new Date()
    const date = [today.getFullYear(), String(today.getMonth() + 1).padStart(2, '0'), String(today.getDate()).padStart(2, '0')].join('-')
    let failEvents = failure === 'initial'
    setMockHandler('timeline.heatmap', async (args) => {
      const { metric } = args as { metric: string }
      if (metric === 'event_sessions' && failEvents) {
        throw new Error('event query failed')
      }
      return { data: [{ date, value: ({ tokens: 15_000, sessions: 5, event_sessions: 2 } as Record<string, number>)[metric] }] }
    })
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    setMenubarView(view)
    const { container } = render(<QueryClientProvider client={client}><MenubarPage /></QueryClientProvider>)
    await waitFor(() => expect(container.querySelector('[data-kpi="sessions"]')).toHaveTextContent('5'))
    if (view === 'heatmap') {
      fireEvent.mouseEnter(container.querySelectorAll('[data-heat-cell]')[111])
    } else {
      fireEvent.focus(container.querySelector('.recharts-surface')!)
    }
    if (failure === 'refetch') {
      expect(await screen.findByText('2 sessions · 15K tokens')).toBeInTheDocument()
      failEvents = true
      await act(async () => {
        await client.invalidateQueries({ queryKey: ['timeline', 'heatmap-range'] })
      })
    }
    expect(await screen.findByText('— sessions · 15K tokens')).toBeInTheDocument()
    expect(container.querySelector('[data-kpi="sessions"]')).toHaveTextContent('5')
    expect(container.querySelector('[data-kpi="tokens"]')).toHaveTextContent('15K')
  })
})
