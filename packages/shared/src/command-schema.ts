import type { JsonValue } from './generated'

export type {
  Command,
  CommandResponse,
  CommandsResponse,
  CreateCommandBody,
  UpdateCommandBody,
} from './generated'

export interface CommandFrontmatter {
  name?: string
  description?: string
  'argument-hint'?: string
  'disable-model-invocation'?: boolean
  'user-invocable'?: boolean
  'allowed-tools'?: string
  model?: string
  effort?: 'high' | 'low' | 'max' | 'medium'
  context?: 'fork'
  agent?: string
  hooks?: JsonValue
  [key: string]: unknown
}
