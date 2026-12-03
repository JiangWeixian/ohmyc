import type { JsonValue } from './generated'

export type {
  CreateSkillBody,
  Skill,
  SkillResponse,
  SkillsResponse,
  UpdateSkillBody,
} from './generated'

export interface SkillFrontmatter {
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
