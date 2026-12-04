import {
  describe,
  expectTypeOf,
  it,
} from 'vitest'

import type { CommandName } from '@ohmyc/shared'

describe('command map', () => {
  it('rejects an unknown command at compile time', () => {
    expectTypeOf<'plugins.lst'>().not.toMatchTypeOf<CommandName>()
  })
})
