// React Query hook for the desktop assistant panel's snapshot: which agent
// sessions need attention. The backend pushes the full snapshot on every
// change, so the cache is written directly from the event.
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'

import { request } from '@/lib/transport'

import type { AssistantSnapshot } from '@ohmyc/shared'

export type {
  AssistantAgent,
  AssistantAgentId,
  AssistantSession,
  AssistantSnapshot,
  AssistantStatus,
  JumpOutcome,
} from '@ohmyc/shared'

export const ASSISTANT_QUERY_KEY = ['assistant'] as const

export function useAssistant() {
  const qc = useQueryClient()

  useEffect(() => {
    let cancelled = false
    const unlisten: Array<() => void> = []
    const filter = { queryKey: ASSISTANT_QUERY_KEY, exact: true }

    function update(snapshot?: AssistantSnapshot) {
      if (cancelled) {
        return
      }
      if (snapshot && Array.isArray(snapshot.agents)) {
        qc.setQueryData(ASSISTANT_QUERY_KEY, snapshot)
      } else {
        // The first fetch may predate subscription. Restart it without
        // reverting a push received while the read was in flight.
        if (!qc.getQueryData(ASSISTANT_QUERY_KEY)) {
          void qc.cancelQueries(filter)
        }
        void qc.invalidateQueries(filter)
      }
    }

    void (async () => {
      try {
        const { subscribe } = await import('../lib/tauri-event-bridge')
        const offChanged = await subscribe<AssistantSnapshot>('assistant:changed', update, 'assistant')
        // Which agents have a rail slot follows the quota provider switches.
        const offSettings = await subscribe('settings:changed', () => update())
        if (cancelled) {
          offChanged()
          offSettings()
        } else {
          unlisten.push(offChanged, offSettings)
          // Events emitted between the first fetch and this subscription
          // were missed; fetch once more now that nothing can slip by.
          update()
        }
      } catch (error) {
        // Outside Tauri there is nothing to subscribe to. Inside it, a
        // refused subscription means live updates are off and only the
        // interval refetch remains, which must not go unnoticed.
        if ('__TAURI_INTERNALS__' in globalThis) {
          console.error('assistant: live updates unavailable', error)
        }
      }
    })()

    return () => {
      cancelled = true
      for (const off of unlisten) {
        off()
      }
    }
  }, [qc])

  return useQuery({
    queryKey: ASSISTANT_QUERY_KEY,
    // Relative times on rows age even when nothing else changes.
    refetchInterval: 30_000,
    queryFn: () => request('assistant.snapshot', {}),
    // React Query applies this at cache commit for both fetches and setQueryData.
    structuralSharing: (previous, incoming) => {
      const current = previous as AssistantSnapshot | undefined
      const next = incoming as AssistantSnapshot
      return current && current.revision >= next.revision ? current : next
    },
  })
}
