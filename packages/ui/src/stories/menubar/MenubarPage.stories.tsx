import {
  expect,
  fireEvent,
  waitFor,
  within,
} from 'storybook/test'

import { MenubarPage } from '@/components/menubar/menubar-page'
import { defaultResolvedSettings, registerMockSettings } from '@/lib/mock-settings'
import { setMockHandler } from '@/lib/transport/mock'
import {
  installQuotaHandlers,
  installTimelineHandlers,
  MenubarFrame,
  withMockTransport,
  withQueryClient,
} from '@/stories/decorators/storybook-decorators'
import { quotaSnapshots } from '@/stories/fixtures/quota'
import {
  burstyMenubarSessions,
  burstyMenubarTokens,
  menubarSessions,
  menubarTokens,
} from '@/stories/fixtures/timeline'

import type { MenubarView } from '@/hooks/use-app-settings'
import type { Meta, StoryObj } from '@storybook/react-vite'

function useMenubarView(view: MenubarView) {
  const settings = defaultResolvedSettings()
  settings.menubarView = { value: view, source: 'settings', envVar: null }
  setMockHandler('settings.get', async () => settings)
}

const populatedHandlers = (tokens = menubarTokens, sessions = menubarSessions) => {
  registerMockSettings()
  installTimelineHandlers({
    years: [2026],
    projects: ['ohmyc'],
    heatmapByMetric: {
      tokens,
      sessions,
      event_sessions: sessions,
    },
    events: { days: [] },
    status: { session_count: 9, last_sync_at: Date.UTC(2026, 5, 19, 12, 0, 0) },
  })
  installQuotaHandlers(quotaSnapshots())
  setMockHandler('setup.status', async () => ({ state: 'ready' }))
}

const emptyHandlers = () => {
  installTimelineHandlers({
    years: [2026],
    projects: [],
    heatmapByMetric: {
      tokens: [],
      sessions: [],
      event_sessions: [],
    },
    events: { days: [] },
    status: { session_count: 0, last_sync_at: null },
  })
  setMockHandler('setup.status', async () => ({ state: 'ready' }))
}

const meta = {
  title: 'Menubar/MenubarPage',
  component: MenubarPage,
  tags: ['test', 'autodocs'],
  decorators: [
    withQueryClient,
    Story => (
      <MenubarFrame>
        <Story />
      </MenubarFrame>
    ),
  ],
} satisfies Meta<typeof MenubarPage>

export default meta

type Story = StoryObj<typeof meta>

export const AreaView: Story = {
  decorators: [withMockTransport(populatedHandlers)],
  play: async ({ canvasElement }) => {
    // Quota section: provider names must label each block — a past edit
    // dropped the name row and left bare 5H/WK bars.
    const canvas = within(canvasElement)
    await canvas.findByText('GLM')
    await canvas.findByText('Codex')
    await canvas.findByText('Claude')
  },
}

export const AreaViewBursty: Story = {
  decorators: [withMockTransport(() => populatedHandlers(burstyMenubarTokens, burstyMenubarSessions))],
  play: async ({ canvasElement }) => {
    await waitFor(() => expect(canvasElement.querySelector('path.recharts-area-curve')).toBeInTheDocument())
  },
}

export const HeatmapView: Story = {
  decorators: [withMockTransport(() => {
    populatedHandlers()
    useMenubarView('heatmap')
  })],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await canvas.findByText('GLM')
    expect(canvasElement.querySelectorAll('[data-heat-cell]').length).toBeGreaterThan(0)
    expect(canvas.queryByRole('tab', { name: 'Heatmap view' })).not.toBeInTheDocument()
  },
}

export const ColumnsView: Story = {
  decorators: [withMockTransport(() => {
    populatedHandlers(burstyMenubarTokens, burstyMenubarSessions)
    useMenubarView('bars')
  })],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await canvas.findByText('GLM')
    await waitFor(() => expect(canvasElement.querySelectorAll('[data-column="over-cap"]').length).toBeGreaterThan(0))
    expect(canvasElement.querySelector('[data-cap-labels]')).toHaveTextContent('↑ 86M')
  },
}

export const QuotaFocusView: Story = {
  decorators: [withMockTransport(() => {
    populatedHandlers()
    useMenubarView('quota')
  })],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await canvas.findByRole('region', { name: 'Quota providers, scrollable' })
    await canvas.findByText('GLM')
    await canvas.findByText('Cursor')
    expect(canvas.queryByRole('tab', { name: 'Heatmap view' })).not.toBeInTheDocument()
  },
}

export const EventSessionsTooltips: Story = {
  decorators: [withMockTransport(() => {
    const today = new Date()
    const date = [today.getFullYear(), String(today.getMonth() + 1).padStart(2, '0'), String(today.getDate()).padStart(2, '0')].join('-')
    installTimelineHandlers({
      years: [today.getFullYear()],
      projects: ['ohmyc'],
      heatmapByMetric: {
        tokens: [{ date, value: 15_000 }],
        sessions: [{ date, value: 5 }],
        event_sessions: [{ date, value: 2 }],
      },
      events: { days: [] },
      status: { session_count: 5, last_sync_at: null },
    })
    setMockHandler('setup.status', async () => ({ state: 'ready' }))
    useMenubarView('heatmap')
  })],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await canvas.findByText('5')
    expect(canvas.queryByRole('tab', { name: 'Area chart view' })).not.toBeInTheDocument()
    expect(canvas.queryByRole('tab', { name: 'Heatmap view' })).not.toBeInTheDocument()
    fireEvent.mouseOver(canvasElement.querySelectorAll('[data-heat-cell]')[111])
    await expect(canvas.findByText('2 sessions · 15K tokens')).resolves.toBeVisible()
    await expect(canvasElement.querySelector('[data-kpi="sessions"]')).toHaveTextContent('5')
  },
}

export const NoActivity: Story = {
  decorators: [withMockTransport(emptyHandlers)],
}

const missingStoreHandlers = () => {
  setMockHandler('setup.status', async () => ({ state: 'missing_store' }))
}

const internalErrorHandlers = () => {
  setMockHandler('setup.status', async () => ({ state: 'internal_error' }))
}

export const Onboarding: Story = {
  decorators: [withMockTransport(missingStoreHandlers)],
}

export const SetupError: Story = {
  decorators: [withMockTransport(internalErrorHandlers)],
}
