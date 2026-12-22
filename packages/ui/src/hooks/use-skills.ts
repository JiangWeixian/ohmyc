import { keepPreviousData, useQuery } from '@tanstack/react-query'

import { REGISTERED_ORIGINS, useSources } from '../state/sources'
import { request } from '@/lib/transport'

import type { Origin } from '@ohmyc/shared'
import type { ItemLocator } from './use-agents'

function buildOriginsParam(selected: Set<Origin>): string | null {
  if (selected.size === REGISTERED_ORIGINS.length) {
    return null
  }
  return [...selected].toSorted().join(',')
}

export function useSkills() {
  const selected = useSources(state => state.selected)
  const originsKey = buildOriginsParam(selected)
  return useQuery({
    queryKey: ['skills', originsKey ?? 'all'],
    queryFn: async () => {
      const args: Record<string, unknown> = {}
      if (originsKey) {
        args.origins = originsKey
      }
      const r = await request('skills.list', args)
      return r.skills
    },
    // Keep the current list on screen while another agent's skills load.
    placeholderData: keepPreviousData,
  })
}

export function useSkill(locator: ItemLocator | null) {
  return useQuery({
    queryKey: ['skills', locator?.locatorId, locator?.name, locator?.source, locator?.pluginId, locator?.scope],
    queryFn: async () => {
      const args: { name: string; locatorId?: string } = { name: locator!.name }
      if (locator!.locatorId) {
        args.locatorId = locator!.locatorId
      }
      const r = await request('skills.get', args)
      return r.skill
    },
    enabled: !!locator,
  })
}
