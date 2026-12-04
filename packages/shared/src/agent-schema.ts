import type { JsonValue } from './generated'

export type {
  Agent,
  AgentResponse,
  AgentsResponse,
  CreateAgentBody,
  Scope as ScopeType,
  UpdateAgentBody,
} from './generated'

export interface AgentFrontmatter {
  name: string
  description: string
  model?: string
  tools?: string[]
  disallowedTools?: string[]
  permissionMode?: 'acceptEdits' | 'bypassPermissions' | 'default' | 'dontAsk' | 'plan'
  maxTurns?: number
  skills?: string[]
  memory?: 'local' | 'project' | 'user'
  background?: boolean
  effort?: 'high' | 'low' | 'max' | 'medium'
  isolation?: 'worktree'
  mcpServers?: JsonValue
  hooks?: JsonValue
  [key: string]: unknown
}
