import { expect, it } from 'vitest'

import { totalSessionTokens } from '@/lib/token-usage'

it.each([
  ['codex', 120],
  ['claude', 160],
  ['opencode', 160],
  [null, 160],
] as const)('counts cached input once for %s sessions', (agent_name, expected) => {
  expect(totalSessionTokens({ agent_name, tokens_input: 100, tokens_output: 20, tokens_cached: 40 })).toBe(expected)
})
