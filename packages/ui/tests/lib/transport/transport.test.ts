import { afterEach, describe, expect, it } from 'vitest'

import { defaultResolvedSettings } from '@/lib/mock-settings'
import { resetMock, setMockHandler } from '@/lib/transport/mock'
import { __setTransportForTests, request, resetTransportForTests } from '@/lib/transport'
import type { CommandName } from '@ohmyc/shared'

function requestUnknownCommand(wire: unknown): Promise<unknown> {
  return request(wire as CommandName, {})
}

describe('transport seam', () => {
  afterEach(() => {
    resetMock()
    resetTransportForTests()
  })

  it('routes wire name to mock handler in tests', async () => {
    const settings = defaultResolvedSettings()
    setMockHandler('settings.get', async () => settings)
    __setTransportForTests('mock')

    const result = await request('settings.get', {})

    expect(result).toEqual(settings)
  })

  it('propagates handler arguments to the mock', async () => {
    let captured: unknown = null
    setMockHandler('timeline.heatmap', async (args) => {
      captured = args
      return { data: [] }
    })
    __setTransportForTests('mock')

    await request('timeline.heatmap', { from: 0, to: 0, metric: 'tokens' })

    expect(captured).toEqual({ from: 0, to: 0, metric: 'tokens' })
  })

  it('rejects with ApiError shape when handler throws', async () => {
    setMockHandler('settings.get', async () => {
      throw Object.assign(new Error('missing'), {
        code: 'NotFound',
        detail: { kind: 'settings', name: 'user' },
      })
    })
    __setTransportForTests('mock')

    await expect(request('settings.get', {})).rejects.toMatchObject({
      code: 'NotFound',
      message: 'missing',
      detail: { kind: 'settings', name: 'user' },
    })
  })

  it('throws when no handler is registered for a wire name', async () => {
    __setTransportForTests('mock')

    await expect(requestUnknownCommand('unknown.op')).rejects.toMatchObject({
      code: 'Internal',
    })
    await expect(requestUnknownCommand('plugins.lst')).rejects.toMatchObject({
      code: 'Internal',
    })
  })
})
