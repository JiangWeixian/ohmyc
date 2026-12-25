// React Query hook for OhMyC app settings — one cache entry shared by the
// settings page and any surface reading resolved values (e.g. theme).
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect } from 'react'

import { request } from '@/lib/transport'

import type { ResolvedSettings, SettingsPatch } from '@ohmyc/shared'

export type {
  MenubarView,
  ResolvedSetting,
  ResolvedSettings,
  SettingSource,
  SettingsPatch,
} from '@ohmyc/shared'

export const SETTINGS_QUERY_KEY = ['app-settings'] as const

/**
 * Resolved app settings from the desktop backend. Subscribes to the
 * `settings:changed` broadcast (payload is the full fresh resolved view) and
 * self-heals on visibility/focus: a hidden webview's JS is suspended, so
 * broadcasts fired while hidden are lost — invalidating on resume keeps the
 * popover and main window consistent without a polling loop.
 */
export function useAppSettings() {
  const qc = useQueryClient()

  useEffect(() => {
    const filter = { queryKey: SETTINGS_QUERY_KEY, exact: true }
    let unlisten: (() => void) | null = null
    let cancelled = false

    void (async () => {
      try {
        const { subscribe } = await import('../lib/tauri-event-bridge')
        const off = await subscribe<ResolvedSettings>('settings:changed', (payload) => {
          if (cancelled) {
            return
          }
          void qc.cancelQueries(filter)
          if (payload && typeof payload === 'object') {
            qc.setQueryData(SETTINGS_QUERY_KEY, payload)
          } else {
            void qc.invalidateQueries(filter)
          }
        })
        if (cancelled) {
          off()
        } else {
          unlisten = off
          // A settings change may have landed before listen() completed.
          void qc.cancelQueries(filter)
          void qc.invalidateQueries(filter)
        }
      } catch {
        // Not running inside Tauri — nothing to subscribe to.
      }
    })()

    return () => {
      cancelled = true
      if (unlisten) {
        unlisten()
      }
    }
  }, [qc])

  useEffect(() => {
    const onVisible = () => {
      if (document.visibilityState === 'visible') {
        void qc.invalidateQueries({ queryKey: SETTINGS_QUERY_KEY })
      }
    }
    document.addEventListener('visibilitychange', onVisible)
    window.addEventListener('focus', onVisible)
    return () => {
      document.removeEventListener('visibilitychange', onVisible)
      window.removeEventListener('focus', onVisible)
    }
  }, [qc])

  return useQuery({
    queryKey: SETTINGS_QUERY_KEY,
    staleTime: 60_000,
    queryFn: () => request('settings.get', {}),
  })
}

/** Write a settings patch; the backend returns the fresh resolved view. */
export function useUpdateSettings() {
  const qc = useQueryClient()
  return async (patch: SettingsPatch) => {
    const resolved = await request('settings.set', { patch })
    void qc.cancelQueries({ queryKey: SETTINGS_QUERY_KEY, exact: true })
    qc.setQueryData(SETTINGS_QUERY_KEY, resolved)
    return resolved
  }
}
