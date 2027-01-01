import {
  expect,
  userEvent,
  waitFor,
  within,
} from 'storybook/test'

import { OnboardingGate } from '@/components/onboarding/onboarding-gate'
import { setMockHandler } from '@/lib/transport/mock'
import { withMockTransport, withQueryClient } from '@/stories/decorators/storybook-decorators'
import { TimelinePluginProvider } from '@/update/timeline-plugin'

import type { SetupStatus } from '@/hooks/use-setup-status'
import type { Meta, StoryObj } from '@storybook/react-vite'

function installSetupStatus(status: SetupStatus): () => void {
  return () => {
    setMockHandler('setup.status', async () => status)
    setMockHandler('update.timeline', async ({ host }) => ({
      host,
      state: 'unavailable',
      managed: false,
      pinned: false,
      identity: null,
      current: null,
      target: null,
      path: null,
      message: 'No user-level installation found.',
    }))
  }
}

const meta = {
  title: 'Product/OnboardingGate',
  component: OnboardingGate,
  tags: ['test', 'autodocs'],
  parameters: {
    layout: 'fullscreen',
  },
  decorators: [withQueryClient, Story => <TimelinePluginProvider><Story /></TimelinePluginProvider>],
} satisfies Meta<typeof OnboardingGate>

export default meta

type Story = StoryObj<typeof meta>

export const MissingStore: Story = {
  decorators: [withMockTransport(installSetupStatus({ state: 'missing_store' }))],
}

export const UnreadableStore: Story = {
  decorators: [withMockTransport(installSetupStatus({ state: 'unreadable_store' }))],
}

export const TimelinePlugin: Story = {
  decorators: [withMockTransport(() => {
    setMockHandler('setup.status', async () => ({ state: 'unreadable_store' }))
    setMockHandler('update.timeline', async ({ host }) => ({
      host,
      state: 'manual',
      managed: false,
      pinned: host === 'opencode',
      identity: host,
      current: '2.0.0',
      target: '2.3.0',
      path: `/Users/dev/plugins/${host}/ohmyc-timeline`,
      message: 'Automatic updates are off.',
    }))
  })],
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    await canvas.findByText('Local monitor store exists but could not be opened.')
    await userEvent.click(canvas.getByRole('button', { name: 'Timeline plugin' }))
    const dialog = await within(canvasElement.ownerDocument.body).findByRole('dialog', { name: 'Timeline plugin' })
    const form = within(dialog)
    await waitFor(() => expect(form.getByText('Pinned 2.0.0 · Target 2.3.0')).toBeVisible())
    const manage = form.getByRole('button', { name: 'Manage selected' })
    await expect(manage).toBeDisabled()
    const openCode = form.getByRole('checkbox', { name: 'OpenCode' })
    await expect(openCode).not.toBeChecked()
    await expect(openCode).toHaveAccessibleDescription(/replaces this npm pin/)
    await userEvent.click(openCode)
    await expect(manage).toBeEnabled()
  },
}

export const InternalError: Story = {
  decorators: [withMockTransport(installSetupStatus({ state: 'internal_error' }))],
}
