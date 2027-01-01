import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react'

import { TimelineContext } from './use-timeline-plugin'
import { Button } from '@/components/ui/button'
import {
  NativeDialog,
  NativeDialogContent,
  NativeDialogDescription,
  NativeDialogFooter,
  NativeDialogHeader,
  NativeDialogTitle,
} from '@/components/uitripled/native-dialog'
import { request } from '@/lib/transport'

import type {
  TimelineAction,
  TimelineHost,
  TimelineInstallation,
  TimelineState,
} from '@/ipc'
import type { ReactNode } from 'react'

const hosts = ['codex', 'opencode', 'antigravity'] as const

const labels = {
  codex: 'Codex',
  opencode: 'OpenCode',
  antigravity: 'Antigravity Desktop',
} satisfies Record<TimelineHost, string>

const sources = {
  codex: 'Codex will use a local OhMyC marketplace. Hook permissions stay unchanged.',
  opencode: 'OpenCode will load a verified local package instead of resolving it through npm.',
  antigravity: 'OhMyC will replace the plugin in its current folder and keep a backup.',
} satisfies Record<TimelineHost, string>

const progress = {
  check: 'Checking…',
  manage: 'Updating…',
  keepManual: 'Saving…',
  stop: 'Stopping…',
  retry: 'Retrying…',
  restore: 'Restoring…',
} satisfies Record<TimelineAction['action'], string>

const statuses = {
  configured: 'Configured',
  eligible: 'Available',
  manual: 'Manual',
  waiting: 'Waiting',
  installed: 'Installed',
  active: 'Active',
  paused: 'Paused',
  restore: 'Recovery needed',
  unavailable: 'Unavailable',
} satisfies Record<TimelineState, string>

interface Row {
  copy?: TimelineInstallation
  pending?: TimelineAction['action']
  error?: string
  selected?: string
}

export function TimelinePluginProvider({ children, suspended = false }: { children: ReactNode; suspended?: boolean }) {
  const [mode, setMode] = useState<'closed' | 'initial' | 'open'>('initial')
  const [rows, setRows] = useState<Partial<Record<TimelineHost, Row>>>({})
  const inflightRef = useRef(new Map<TimelineHost, TimelineAction>())

  const run = useCallback(async (host: TimelineHost, action: TimelineAction) => {
    const requests = inflightRef.current
    if (requests.has(host) && action.action !== 'stop') {
      return
    }
    requests.set(host, action)
    setRows(previous => ({ ...previous, [host]: { copy: previous[host]?.copy, pending: action.action } }))
    try {
      const copy = await request('update.timeline', { host, action })
      if (requests.get(host) !== action) {
        return
      }
      setRows(previous => ({ ...previous, [host]: { copy } }))
      if (copy.state === 'eligible' || copy.state === 'restore') {
        setMode(previous => previous === 'initial' ? 'open' : previous)
      }
    } catch (error) {
      if (requests.get(host) === action) {
        const message = error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error)
        setRows(previous => ({ ...previous, [host]: { copy: previous[host]?.copy, error: message } }))
      }
    } finally {
      if (requests.get(host) === action) {
        requests.delete(host)
      }
    }
  }, [])

  const check = useCallback(() => {
    for (const host of hosts) {
      void run(host, { action: 'check' })
    }
  }, [run])

  const open = useCallback(() => {
    setMode('open')
    check()
  }, [check])

  useEffect(() => {
    let cancelled = false
    queueMicrotask(() => {
      if (!cancelled) {
        check()
      }
    })
    return () => {
      cancelled = true
    }
  }, [check])

  const visible = mode === 'open' && !suspended
  useEffect(() => {
    if (!visible) {
      return
    }
    const interval = setInterval(() => {
      for (const host of hosts) {
        const row = rows[host]
        if (!row?.error && row?.copy?.managed && ['waiting', 'installed', 'active'].includes(row.copy.state)) {
          void run(host, { action: 'check' })
        }
      }
    }, 30_000)
    return () => clearInterval(interval)
  }, [visible, rows, run])

  const selected = hosts.filter(host => rows[host]?.selected)
  return (
    <TimelineContext.Provider value={open}>
      {children}
      <NativeDialog open={visible} onOpenChange={() => setMode('closed')}>
        <NativeDialogContent className="max-h-[calc(100dvh-32px)] w-[calc(100vw-32px)] max-w-[560px] overflow-y-auto border-[var(--border-default)] bg-[var(--surface-overlay)] text-[var(--text-primary)]">
          <NativeDialogHeader>
            <NativeDialogTitle>Timeline plugin</NativeDialogTitle>
            <NativeDialogDescription className="text-[var(--text-secondary)]">
              Choose which installations OhMyC updates now and with future app releases.
              Each update uses the build tested with OhMyC and waits for the host to close.
            </NativeDialogDescription>
          </NativeDialogHeader>
          <div className="min-w-0 divide-y divide-[var(--border-default)] border-y border-[var(--border-default)]">
            {hosts.map((host) => {
              const row = rows[host] ?? {}
              return (
                <InstallationRow
                  key={host}
                  host={host}
                  row={row}
                  onSelect={identity => setRows(previous => ({ ...previous, [host]: { ...previous[host], selected: identity } }))}
                  onAction={action => run(host, action)}
                />
              )
            })}
          </div>
          <NativeDialogFooter>
            <Button variant="ghost" disabled={hosts.every(host => rows[host]?.pending)} onClick={check}>
              Check again
            </Button>
            <Button
              disabled={selected.length === 0}
              onClick={() => {
                for (const host of selected) {
                  const identity = rows[host]?.selected
                  if (identity) {
                    void run(host, { action: 'manage', identity })
                  }
                }
              }}
            >
              Manage selected
            </Button>
          </NativeDialogFooter>
        </NativeDialogContent>
      </NativeDialog>
    </TimelineContext.Provider>
  )
}

function InstallationRow({ host, row, onSelect, onAction }: {
  host: TimelineHost
  row: Row
  onSelect: (identity?: string) => void
  onAction: (action: TimelineAction) => void
}) {
  const { copy, pending, error, selected } = row
  const descriptionId = useId()
  const identity = copy?.state === 'eligible' || copy?.state === 'manual' ? copy.identity : null
  const source = copy?.pinned
    ? 'Managing replaces this npm pin with a verified local package that updates with OhMyC.'
    : sources[host]
  const currentLabel = copy?.pinned ? 'Pinned' : 'Current'
  const title = labels[host]
  const busy = Boolean(pending)
  const status = error ? 'Action failed' : copy && statuses[copy.state]
  return (
    <section aria-label={title} className="space-y-1 break-words py-3 text-[13px] text-[var(--text-secondary)]">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <label className="flex items-center gap-2 text-sm font-medium text-[var(--text-primary)]">
          {identity && (
            <input
              type="checkbox"
              aria-describedby={descriptionId}
              className="size-4 accent-[var(--accent-primary)]"
              disabled={busy || Boolean(error)}
              checked={selected === identity}
              onChange={event => onSelect(event.target.checked ? identity : undefined)}
            />
          )}
          {title}
        </label>
        <span role="status">{pending ? progress[pending] : status}</span>
      </div>
      {copy && (
        <>
          {copy.current && (
            <p className="break-all font-mono text-xs">
              {copy.state === 'restore' ? 'Previous' : currentLabel} {copy.current}
              {copy.target && copy.current !== copy.target && <> · Target {copy.target}</>}
            </p>
          )}
          {copy.path && <p className="break-all font-mono text-xs">{copy.path}</p>}
          {copy.message && <p className="[overflow-wrap:anywhere]">{copy.message}</p>}
          {identity && <p id={descriptionId}>{source}</p>}
          <div className="flex flex-wrap gap-2 empty:hidden">
            {identity && copy.state === 'eligible' && (
              <Button size="sm" variant="outline" disabled={busy || Boolean(error)} onClick={() => onAction({ action: 'keepManual', identity })}>
                Keep manual
              </Button>
            )}
            {copy.state === 'paused' && (
              <Button size="sm" variant="outline" disabled={busy} onClick={() => onAction({ action: 'retry' })}>
                Retry
              </Button>
            )}
            {copy.state === 'restore' && (
              <Button size="sm" variant="outline" disabled={busy} onClick={() => onAction({ action: 'restore' })}>
                Restore previous installation
              </Button>
            )}
            {(copy.managed || pending === 'manage' || pending === 'stop') && (
              <Button size="sm" variant="outline" disabled={pending === 'stop'} onClick={() => onAction({ action: 'stop' })}>
                Stop managing
              </Button>
            )}
          </div>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
