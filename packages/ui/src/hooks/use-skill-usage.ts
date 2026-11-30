import { useQuery } from '@tanstack/react-query'

import { request } from '@/lib/transport'
import { REGISTERED_ORIGINS, useSources } from '@/state/sources'

import type { SkillUsage } from '@/lib/skill-usage'

interface SkillUsageResponse {
  data: SkillUsage[]
}

export function useSkillUsage() {
  const selected = useSources(state => state.selected)
  const origins = selected.size === REGISTERED_ORIGINS.length ? null : [...selected].toSorted().join(',')
  return useQuery({
    queryKey: ['timeline', 'skill-usage', origins ?? 'all'],
    queryFn: async () => {
      const response = await request<SkillUsageResponse>('timeline.skill_usage', origins ? { origins } : {})
      return response.data
    },
  })
}
