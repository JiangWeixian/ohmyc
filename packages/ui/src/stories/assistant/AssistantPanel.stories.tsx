import {
  expect,
  fireEvent,
  waitFor,
  within,
} from 'storybook/test'

import { AssistantPanel } from '@/components/assistant/assistant-panel'
import { setMockHandler } from '@/lib/transport/mock'
import {
  installQuotaHandlers,
  withMockTransport,
  withQueryClient,
} from '@/stories/decorators/storybook-decorators'
import { assistantSnapshot } from '@/stories/fixtures/assistant'
import { quotaSnapshots } from '@/stories/fixtures/quota'

import type { JumpOutcome } from '@/hooks/use-assistant'
import type { Meta, StoryObj } from '@storybook/react-vite'

const widths = { mini: 120, stack: 520, list: 520, rail: 186, hoverRail: 186, panel: 722 }

const confirmed: JumpOutcome = { outcome: 'confirmed' }

function handlers(outcome: JumpOutcome = confirmed, mirrored = false, sample: 'idle' | 'long' | 'single' | 'stack' = 'stack') {
  return () => {
    const snapshot = assistantSnapshot()
    const codex = snapshot.agents[0]!
    const recent = codex.sessions[0]!
    recent.replyPreview = 'The poller now backs off after a rate limit.'
    recent.lastActivityAtMs = Date.now()
    if (sample === 'idle' || sample === 'single') {
      snapshot.agents = [codex]
      if (sample === 'idle') {
        codex.sessions = []
      }
    }
    if (sample === 'long') {
      for (let i = 1; i <= 4; i++) {
        codex.sessions.push({
          ...recent,
          sessionId: `older-${i}`,
          title: `Inspect the quota report for day ${i}`,
          lastActivityAtMs: Date.now() - i * 600_000,
        })
      }
    }
    setMockHandler('assistant.snapshot', async () => snapshot)
    installQuotaHandlers(quotaSnapshots())
    setMockHandler('assistant.set_layout', async ({ surface, rows }) => {
      const frame = document.querySelector<HTMLElement>('[data-assistant-frame]')
      const height = surface === 'list'
        ? Math.min(400, Math.max(100, rows * 72 - 8))
        : (surface === 'stack' || surface === 'mini' ? 100 : 400)
      if (frame) {
        frame.style.width = `${widths[surface]}px`
        frame.style.setProperty('--assistant-height', `${height}px`)
      }
      return { expanded: ['rail', 'panel', 'list'].includes(surface), mirrored, miniTop: (height - 100) / 2 }
    })
    setMockHandler('assistant.open_session', async () => outcome)
    setMockHandler('assistant.mark_viewed', async () => true)
    setMockHandler('assistant.start_drag', async () => null)
  }
}

const meta = {
  title: 'Assistant/AssistantPanel',
  component: AssistantPanel,
  tags: ['test', 'autodocs'],
  decorators: [
    withQueryClient,
    Story => (
      <div className="p-8">
        <div data-assistant-frame className="flex h-[400px] w-[120px] max-w-full items-center [--assistant-height:100px]">
          <Story />
        </div>
      </div>
    ),
  ],
} satisfies Meta<typeof AssistantPanel>

export default meta

type Story = StoryObj<typeof meta>

async function expand(canvasElement: HTMLElement, agent: RegExp) {
  const canvas = within(canvasElement)
  fireEvent.click(await canvas.findByRole('button', { name: /^Agent quotas/ }))
  fireEvent.click(await canvas.findByRole('button', { name: agent }))
  return canvas.findByRole('listbox')
}

export const Mini: Story = {
  decorators: [withMockTransport(handlers(undefined, false, 'idle'))],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await expect(await canvas.findByRole('button', { name: /Unread replies, 0/ })).toBeVisible()
  },
}

export const SingleReply: Story = {
  decorators: [withMockTransport(handlers(undefined, false, 'single'))],
  play: async ({ canvasElement }) => {
    await within(canvasElement).findByText('The poller now backs off after a rate limit.')
  },
}

export const Stack: Story = {
  decorators: [withMockTransport(handlers())],
  play: async ({ canvasElement }) => {
    await within(canvasElement).findByRole('button', { name: /Show 4 unread replies/ })
  },
}

export const Unread: Story = {
  decorators: [withMockTransport(handlers(undefined, false, 'long'))],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    fireEvent.click(await canvas.findByRole('button', { name: /Show 8 unread replies/ }))
    const list = await canvas.findByRole('region', { name: 'Unread replies' })
    await waitFor(() => expect(list.scrollHeight).toBeGreaterThan(list.clientHeight))
  },
}

export const TaskQueue: Story = {
  decorators: [withMockTransport(handlers())],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    fireEvent.click(await canvas.findByRole('button', { name: /Task queue, 6/ }))
    await canvas.findByText('Refactor provider glyph imports')
    await canvas.findByText('Needs approval')
    await canvas.findByText(/Replied · The poller/)
  },
}

export const Rail: Story = {
  decorators: [withMockTransport(handlers())],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    fireEvent.click(await canvas.findByRole('button', { name: /^Agent quotas/ }))
    await canvas.findByRole('button', { name: /OpenCode.*1 waiting on approval/ })
    await expect(canvas.queryByRole('listbox')).toBeNull()
  },
}

export const Queue: Story = {
  decorators: [withMockTransport(handlers())],
  play: async ({ canvasElement }) => {
    const list = await expand(canvasElement, /^OpenCode/)
    const rows = within(list).getAllByRole('option')
    await expect(within(rows[0]!).getByText('Needs approval')).toBeInTheDocument()
    await expect(rows).toHaveLength(6)
  },
}

export const UnconfirmedJump: Story = {
  decorators: [withMockTransport(handlers({
    outcome: 'unconfirmed',
    reason: 'Opened in Codex. Landing can\'t be verified, so it stays unread',
  }))],
  play: async ({ canvasElement }) => {
    const list = await expand(canvasElement, /^Codex/)
    fireEvent.click(within(list).getByText('Tighten the quota poller backoff'))
    await waitFor(() => expect(within(list).getByText(/stays unread/)).toBeInTheDocument())
    await expect(within(list).getByText('Replied')).toBeInTheDocument()
  },
}

export const MirroredAtRightEdge: Story = {
  decorators: [withMockTransport(handlers({ outcome: 'confirmed' }, true))],
  play: async ({ canvasElement }) => {
    await expand(canvasElement, /^OpenCode/)
  },
}
