export type * from './generated'
export type {
  AppSettingsFile as SettingsPatch,
  Metric as TimelineMetric,
  QuotaProvider as QuotaProviderId,
} from './generated'
export type { CommandMap, CommandName } from './commands'

export interface RenderBadge {
  kind: 'mono' | 'pill'
  label: string
  tone?: 'neutral' | 'warn'
}
