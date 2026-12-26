import {
  describe,
  expectTypeOf,
  it,
} from 'vitest'

import type { CommandName } from '@/ipc'

describe('command map', () => {
  it('rejects an unknown command at compile time', () => {
    expectTypeOf<'plugins.lst'>().not.toMatchTypeOf<CommandName>()
  })
})
