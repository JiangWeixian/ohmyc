import {
  keepPreviousData,
  useQueries,
  useQuery,
} from '@tanstack/react-query'

import { summarizeUsage } from '@/lib/skill-usage'
import { request } from '@/lib/transport'
import { REGISTERED_ORIGINS, useSources } from '@/state/sources'

import type { SkillUsage, UsageSummary } from '@/lib/skill-usage'
import type { Origin } from '@ohmyc/shared'
import type { UseQueryResult } from '@tanstack/react-query'

/** Every agent, or one registered agent. */
export type AgentScope = Origin | 'all'

export const AGENT_SCOPES: readonly AgentScope[] = ['all', ...REGISTERED_ORIGINS]

function usageQuery(origins: string | null) {
  return {
    queryKey: ['timeline', 'skill-usage', origins ?? 'all'],
    queryFn: async () => {
      const response = await request('timeline.skill_usage', origins ? { origins } : {})
      return response.data
    },
  }
}

export function useSkillUsage() {
  const selected = useSources(state => state.selected)
  const origins = selected.size === REGISTERED_ORIGINS.length ? null : [...selected].toSorted().join(',')
  return useQuery({ ...usageQuery(origins), placeholderData: keepPreviousData })
}

function combineTotals(results: UseQueryResult<SkillUsage[]>[]): Partial<Record<AgentScope, UsageSummary>> {
  return Object.fromEntries(results.flatMap((result, index) => (result.data ? [[AGENT_SCOPES[index], summarizeUsage(result.data)]] : [])))
}

/** Recorded-use totals per scope. Single-agent scopes share cache entries with `useSkillUsage`, so switching agents reads from cache. */
export function useAgentUsageTotals() {
  return useQueries({
    queries: AGENT_SCOPES.map(scope => usageQuery(scope === 'all' ? null : scope)),
    combine: combineTotals,
  })
}
