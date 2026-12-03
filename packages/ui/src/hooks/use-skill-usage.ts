import { useQuery } from '@tanstack/react-query'

import { request } from '@/lib/transport'
import { REGISTERED_ORIGINS, useSources } from '@/state/sources'

export function useSkillUsage() {
  const selected = useSources(state => state.selected)
  const origins = selected.size === REGISTERED_ORIGINS.length ? null : [...selected].toSorted().join(',')
  return useQuery({
    queryKey: ['timeline', 'skill-usage', origins ?? 'all'],
    queryFn: async () => {
      const response = await request('timeline.skill_usage', origins ? { origins } : {})
      return response.data
    },
  })
}
