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

/**
 * Stands in for the native window: it resizes between the 56px rail and the
 * 592px panel when the component asks, as the desktop runtime does.
 */
function handlers(outcome: JumpOutcome, mirrored = false) {
  return () => {
    setMockHandler('assistant.snapshot', async () => assistantSnapshot())
    installQuotaHandlers(quotaSnapshots())
    setMockHandler('assistant.set_expanded', async ({ expanded }) => {
      const frame = document.querySelector<HTMLElement>('[data-assistant-frame]')
      if (frame) {
        frame.style.width = expanded ? '592px' : '56px'
      }
      return { expanded, mirrored: expanded && mirrored }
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
        <div data-assistant-frame className="h-[400px] w-14">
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
  fireEvent.click(await canvas.findByRole('button', { name: agent }))
  return canvas.findByRole('listbox')
}

export const Rail: Story = {
  decorators: [withMockTransport(handlers({ outcome: 'confirmed' }))],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await canvas.findByRole('button', { name: /OpenCode.*1 waiting on approval/ })
    await expect(canvas.queryByRole('listbox')).toBeNull()
  },
}

export const Queue: Story = {
  decorators: [withMockTransport(handlers({ outcome: 'confirmed' }))],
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
