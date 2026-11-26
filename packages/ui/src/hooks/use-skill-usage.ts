import { useQuery } from '@tanstack/react-query'

import { request } from '@/lib/transport'

import type { SkillUsage } from '@/lib/skill-usage'

interface SkillUsageResponse {
  data: SkillUsage[]
}

export function useSkillUsage() {
  return useQuery({
    queryKey: ['timeline', 'skill-usage'],
    queryFn: async () => {
      const response = await request<SkillUsageResponse>('timeline.skill_usage')
      return response.data
    },
  })
}
