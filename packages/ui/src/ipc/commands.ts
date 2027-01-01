import type {
  AgentResponse,
  AgentsResponse,
  AppSettingsFile as SettingsPatch,
  AssistantAgentId,
  AssistantLayout,
  AssistantSnapshot,
  AssistantSurface,
  CommandResponse,
  CommandsResponse,
  CreateAgentBody,
  CreateCommandBody,
  CreateSkillBody,
  DeleteOk,
  EventsResult,
  GetAgent,
  GetCommand,
  GetModelConfig,
  GetSkill,
  HeatmapResponse,
  HooksResponse,
  JsonValue,
  JumpOutcome,
  ListAgents,
  ListCommands,
  ListModelConfigs,
  ListSkills,
  LspResponse,
  MarketplaceResponse,
  MarketplacesResponse,
  McpResponse,
  Metric as TimelineMetric,
  ModelConfig,
  PluginResponse,
  PluginsResponse,
  ProjectsResponse,
  ResolvedSettings,
  SessionDetail,
  SetupStatus,
  SkillResponse,
  SkillsResponse,
  SkillUsageResponse,
  TimelineAction,
  TimelineHost,
  TimelineInstallation,
  TimelineStatus,
  TimelineSummary,
  UpdateAgentBody,
  UpdateChannel,
  UpdateCommandBody,
  UpdateEnvelope,
  UpdateSkillBody,
  UsageSnapshot,
  YearsResponse,
} from './generated'

export interface CommandMap {
  'agents.list': { args: { origins?: JsonValue }; result: AgentsResponse }
  'agents.get': { args: { name: string; locatorId?: string }; result: AgentResponse }
  'skills.list': { args: { origins?: JsonValue }; result: SkillsResponse }
  'skills.get': { args: { name: string; locatorId?: string }; result: SkillResponse }
  'commands.list': { args: { origins?: JsonValue }; result: CommandsResponse }
  'commands.get': { args: { name: string; locatorId?: string }; result: CommandResponse }
  'plugins.list': { args: { origins?: JsonValue }; result: PluginsResponse }
  'plugins.get': { args: { id: string; locatorId?: string }; result: PluginResponse }
  'marketplaces.list': { args: Record<string, never>; result: MarketplacesResponse }
  'marketplaces.get': { args: { id: string }; result: MarketplaceResponse }
  'configs.mcp': { args: Record<string, never>; result: McpResponse }
  'configs.hooks': { args: Record<string, never>; result: HooksResponse }
  'configs.lsp': { args: Record<string, never>; result: LspResponse }
  'settings.get': { args: Record<string, never>; result: ResolvedSettings }
  'settings.set': { args: { patch: SettingsPatch }; result: ResolvedSettings }
  'settings.open_input_monitoring': { args: Record<string, never>; result: void }
  'setup.status': { args: Record<string, never>; result: SetupStatus }
  'timeline.heatmap': {
    args: { from: number; to: number; metric: TimelineMetric; project?: string }
    result: HeatmapResponse
  }
  'timeline.events': {
    args: { from?: number; to?: number; project?: string; limit?: number; cursor?: string }
    result: EventsResult
  }
  'timeline.session': { args: { id: string }; result: SessionDetail | null }
  'timeline.projects': { args: Record<string, never>; result: ProjectsResponse }
  'timeline.years': { args: Record<string, never>; result: YearsResponse }
  'timeline.status': { args: Record<string, never>; result: TimelineStatus }
  'timeline.summary': { args: { from: number; to: number }; result: TimelineSummary }
  'timeline.skill_usage': { args: { origins?: string }; result: SkillUsageResponse }
  'quota.list': { args: Record<string, never>; result: UsageSnapshot[] }
  'quota.refresh': { args: Record<string, never>; result: UsageSnapshot[] }
  'update.get_state': { args: Record<string, never>; result: UpdateEnvelope }
  'update.timeline': { args: { host: TimelineHost; action: TimelineAction }; result: TimelineInstallation }
  'update.check': { args: Record<string, never>; result: UpdateEnvelope }
  'update.set_channel': { args: { channel: UpdateChannel }; result: UpdateEnvelope }
  'update.install_and_restart': { args: Record<string, never>; result: void }
  'assistant.snapshot': { args: Record<string, never>; result: AssistantSnapshot }
  'assistant.set_layout': { args: { surface: AssistantSurface; rows: number }; result: AssistantLayout }
  'assistant.start_drag': { args: Record<string, never>; result: null }
  'assistant.open_session': {
    args: { agent: AssistantAgentId; sessionId: string; expectedTurnId?: string }
    result: JumpOutcome
  }
  'assistant.mark_viewed': { args: { agent: AssistantAgentId; sessionId: string; turnId: string }; result: boolean }
  'store.agents_list': { args: Record<string, never>; result: ListAgents }
  'store.agents_get': { args: { name: string }; result: GetAgent }
  'store.agents_create': { args: { body: CreateAgentBody }; result: GetAgent }
  'store.agents_update': { args: { name: string; body: UpdateAgentBody }; result: GetAgent }
  'store.agents_delete': { args: { name: string; force?: boolean }; result: DeleteOk }
  'store.skills_list': { args: Record<string, never>; result: ListSkills }
  'store.skills_get': { args: { name: string }; result: GetSkill }
  'store.skills_create': { args: { body: CreateSkillBody }; result: GetSkill }
  'store.skills_update': { args: { name: string; body: UpdateSkillBody }; result: GetSkill }
  'store.skills_delete': { args: { name: string; force?: boolean }; result: DeleteOk }
  'store.commands_list': { args: Record<string, never>; result: ListCommands }
  'store.commands_get': { args: { name: string }; result: GetCommand }
  'store.commands_create': { args: { body: CreateCommandBody }; result: GetCommand }
  'store.commands_update': { args: { name: string; body: UpdateCommandBody }; result: GetCommand }
  'store.commands_delete': { args: { name: string; force?: boolean }; result: DeleteOk }
  'store.model_configs_list': { args: Record<string, never>; result: ListModelConfigs }
  'store.model_configs_get': { args: { name: string }; result: GetModelConfig }
  'store.model_configs_create': { args: { body: ModelConfig }; result: GetModelConfig }
  'store.model_configs_update': { args: { name: string; body: JsonValue }; result: GetModelConfig }
  'store.model_configs_delete': { args: { name: string; force?: boolean }; result: DeleteOk }
}

export type CommandName = keyof CommandMap
