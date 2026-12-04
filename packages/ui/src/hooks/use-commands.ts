import { useQuery } from '@tanstack/react-query'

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

export function useCommands() {
  const selected = useSources(state => state.selected)
  const originsKey = buildOriginsParam(selected)
  return useQuery({
    queryKey: ['commands', originsKey ?? 'all'],
    queryFn: async () => {
      const args: Record<string, unknown> = {}
      if (originsKey) {
        args.origins = originsKey
      }
      const r = await request('commands.list', args)
      return r.commands
    },
  })
}

export function useCommand(locator: ItemLocator | null) {
  return useQuery({
    queryKey: ['commands', locator?.locatorId, locator?.name, locator?.source, locator?.pluginId, locator?.scope],
    queryFn: async () => {
      const args: { name: string; locator_id?: string } = { name: locator!.name }
      if (locator!.locatorId) {
        args.locator_id = locator!.locatorId
      }
      const r = await request('commands.get', args)
      return r.command
    },
    enabled: !!locator,
  })
}
