// Menubar popover Quota section (DESIGN.md §Quota): below the Activity KPI
// cells, the 3 most-constrained providers with displayable data — highest
// used% across account-level windows. Status `ok` plus transient failures
// still carrying stale bars (rendered dimmed); the section hides only when
// nothing has data at all. Model-specific windows (Claude's sonnet weekly…)
// stay on the main page and never enter the popover. No pace ticks here.

import {
  computePressure,
  formatCountdownShort,
  formatUpdatedAgoShort,
  HEAT_FILL_CLASS,
  heatBucket,
  latestFetchedAt,
  PROVIDER_META,
  windowTagShort,
} from '@/components/quota/format'
import { useQuota } from '@/hooks/use-quota'
import { cn } from '@/lib/utils'

import type { UsageSnapshot, UsageWindow } from '@/hooks/use-quota'
import type { KeyboardEvent } from 'react'

function accountWindows(snapshot: UsageSnapshot): UsageWindow[] {
  return snapshot.windows.filter(window => window.model == null || snapshot.provider === 'antigravity')
}

/** Max used% across account-level windows; unknown percents rank lowest. */
function constraintScore(snapshot: UsageSnapshot): number {
  let max = -1
  for (const window of accountWindows(snapshot)) {
    const used = window.usedPercent ?? -1
    if (used > max) {
      max = used
    }
  }
  return max
}

function displayableSnapshots(snapshots: UsageSnapshot[]): UsageSnapshot[] {
  return snapshots
    .filter(snapshot => snapshot.status === 'ok' || accountWindows(snapshot).length > 0)
    .toSorted((a, b) => constraintScore(b) - constraintScore(a))
}

function PopoverWindowRow({ window, nowMs }: { window: UsageWindow; nowMs: number }) {
  const used = window.usedPercent
  const countdown = window.resetsAt ? formatCountdownShort(window.resetsAt, nowMs) : null
  return (
    <div className="grid grid-cols-[22px_1fr_auto] items-center gap-2">
      <span className="font-mono-theme text-[9px] font-[510] uppercase tracking-wider text-[var(--text-quaternary)]">
        {windowTagShort(window)}
      </span>
      <div className="relative h-[5px] w-full rounded-[3px] bg-[var(--heat-0)]">
        {used != null && (
          <div
            className={cn('absolute inset-y-0 left-0 rounded-[3px]', HEAT_FILL_CLASS[heatBucket(used)])}
            style={{ width: `${Math.min(100, Math.max(0, used))}%` }}
          />
        )}
      </div>
      {/* Fixed 11ch (mono) value column: the longest content "100% · 30d" is
          10 chars, so every row's bar track gets the same 1fr width. */}
      <span className="w-[11ch] shrink-0 whitespace-nowrap text-right font-mono-theme text-[10px] text-[var(--text-tertiary)]">
        <b className="font-[510] text-[var(--text-primary)]">
          {used == null ? '—' : `${Math.round(used)}%`}
        </b>
        {countdown && ` · ${countdown}`}
      </span>
    </div>
  )
}

function PressureStrip({
  label,
  used,
  meta,
}: {
  label: string
  used: number
  meta?: string | null
}) {
  return (
    <div className="grid grid-cols-[auto_1fr_auto] items-center gap-2">
      <span className="font-mono-theme text-[9px] font-[510] uppercase tracking-wider text-[var(--text-quaternary)]">
        {label}
      </span>
      <div className="relative h-[4px] w-full rounded-[2px] bg-[var(--heat-0)]">
        <div
          className={cn('absolute inset-y-0 left-0 rounded-[2px]', HEAT_FILL_CLASS[heatBucket(used)])}
          style={{ width: `${Math.min(100, Math.max(0, used))}%` }}
        />
      </div>
      <span className="whitespace-nowrap text-right font-mono-theme text-[10px] text-[var(--text-tertiary)]">
        <b className="font-[510] text-[var(--text-primary)]">{Math.round(used)}%</b>
        {meta && ` · ${meta}`}
      </span>
    </div>
  )
}

export function MenubarQuotaSection({ nowMs }: { nowMs: number }) {
  const { data } = useQuota()
  const snapshots = data ?? []

  // Healthy providers plus transient failures with last-known windows.
  const ranked = displayableSnapshots(snapshots)
  const shown = ranked.slice(0, 3)
  // "+N more" counts only providers that could actually render a row —
  // one with only model-specific windows would otherwise inflate the count.
  const moreCount = ranked.length - shown.length

  if (shown.length === 0) {
    return null
  }

  // Header age tracks the shown providers, not the freshest snapshot overall —
  // Claude's always-fresh "unsupported" snapshots would otherwise mask
  // everything being stale.
  const fetchedAtMs = latestFetchedAt(shown)

  const pressure = computePressure(snapshots)
  const peakMeta = pressure.peakProvider && pressure.peakWindow
    ? `${PROVIDER_META[pressure.peakProvider].name} ${windowTagShort(pressure.peakWindow)}${
        pressure.peakWindow.resetsAt
          ? ` · ${formatCountdownShort(pressure.peakWindow.resetsAt, nowMs) ?? ''}`
          : ''
      }`
    : null

  return (
    <>
      <div className="mb-3.5 mt-1 border-t border-[var(--border-subtle)]" />
      <div className="mb-2.5 flex items-baseline justify-between">
        {/* menubar-title carries the themeable ▌ prefix from CSS. */}
        <span className="menubar-title">Quota</span>
        <span className="font-mono-theme text-[9px] text-[var(--text-quaternary)]">
          {fetchedAtMs == null ? '' : formatUpdatedAgoShort(fetchedAtMs, nowMs)}
        </span>
      </div>
      {pressure.avg != null && pressure.peak != null && (
        <div className="mb-3 flex flex-col gap-2">
          <PressureStrip label="avg" used={pressure.avg} meta={`${pressure.participating} CLIs`} />
          <PressureStrip label="peak" used={pressure.peak} meta={peakMeta} />
        </div>
      )}
      <div className="flex flex-col gap-3.5">
        {shown.map(snapshot => (
          <div
            key={snapshot.provider}
            className={cn('flex flex-col gap-1.5', snapshot.status !== 'ok' && 'opacity-50')}
          >
            <div className="flex items-center gap-1.5">
              <span className="font-mono-theme text-[11px] font-[510] text-[var(--text-primary)]">
                {PROVIDER_META[snapshot.provider].name}
              </span>
            </div>
            {accountWindows(snapshot).map(window => (
              <PopoverWindowRow
                key={`${windowTagShort(window)}|${window.windowSeconds ?? ''}|${window.resetsAt ?? ''}`}
                window={window}
                nowMs={nowMs}
              />
            ))}
          </div>
        ))}
      </div>
      {moreCount > 0 && (
        // The popover's own footer already carries the Open OhMyC action, so
        // this row only reports the collapsed count (stale entries included).
        <div className="mt-2.5 font-mono-theme text-[10px] text-[var(--text-quaternary)]">
          {`+ ${moreCount} more`}
        </div>
      )}
    </>
  )
}

function QuotaFocusStatus({ children }: { children: string }) {
  return (
    <div className="py-10 text-center">
      <div className="menubar-title mb-2">Quota</div>
      <p className="text-xs text-[var(--text-tertiary)]">{children}</p>
    </div>
  )
}

function scrollProviderList(event: KeyboardEvent<HTMLDivElement>) {
  const element = event.currentTarget
  const page = element.clientHeight || 200
  switch (event.key) {
    case 'ArrowDown': {
      element.scrollTop += 40
      break
    }
    case 'ArrowUp': {
      element.scrollTop -= 40
      break
    }
    case 'PageDown': {
      element.scrollTop += page
      break
    }
    case 'PageUp': {
      element.scrollTop -= page
      break
    }
    case 'Home': {
      element.scrollTop = 0
      break
    }
    case 'End': {
      element.scrollTop = element.scrollHeight
      break
    }
    default: {
      return
    }
  }
  event.preventDefault()
}

export function MenubarQuotaFocus({ nowMs }: { nowMs: number }) {
  const { data, isLoading, isError } = useQuota()
  if (isLoading) {
    return <QuotaFocusStatus>Loading quota…</QuotaFocusStatus>
  }

  const ranked = displayableSnapshots(data ?? [])
  if (ranked.length === 0) {
    return <QuotaFocusStatus>{isError ? 'Quota unavailable' : 'No quota data yet'}</QuotaFocusStatus>
  }

  const shown = ranked.slice(0, 4)
  const moreCount = ranked.length - shown.length
  const pressure = computePressure(data ?? [])
  const fetchedAtMs = latestFetchedAt(shown)
  const peakMeta = pressure.peakProvider && pressure.peakWindow
    ? `${PROVIDER_META[pressure.peakProvider].name} ${windowTagShort(pressure.peakWindow)}`
    : null

  return (
    <div>
      <div className="mb-3 flex items-baseline justify-between">
        <span className="menubar-title">Quota</span>
        <span className="font-mono-theme text-[9px] text-[var(--text-quaternary)]">
          {fetchedAtMs == null ? '' : formatUpdatedAgoShort(fetchedAtMs, nowMs)}
        </span>
      </div>
      <div className="mb-4 grid grid-cols-2 gap-3 border-b border-[var(--border-subtle)] pb-4">
        <div>
          <div className="mb-1 font-mono-theme text-[9px] uppercase text-[var(--text-quaternary)]">Avg used</div>
          <div data-testid="quota-avg" className="font-mono-theme text-xl font-[510]">
            {pressure.avg == null ? '—' : `${Math.round(pressure.avg)}%`}
          </div>
        </div>
        <div>
          <div className="mb-1 font-mono-theme text-[9px] uppercase text-[var(--text-quaternary)]">
            Peak{peakMeta ? ` · ${peakMeta}` : ''}
          </div>
          <div data-testid="quota-peak" className="font-mono-theme text-xl font-[510]">
            {pressure.peak == null ? '—' : `${Math.round(pressure.peak)}%`}
          </div>
        </div>
      </div>
      <div
        role="region"
        aria-label="Quota providers, scrollable"
        tabIndex={0}
        onKeyDown={scrollProviderList}
        className="max-h-[min(50vh,420px)] overflow-y-auto pr-1"
      >
        <div className="flex flex-col gap-3.5">
          {shown.map(snapshot => (
            <div
              key={snapshot.provider}
              data-quota-provider={snapshot.provider}
              className={cn('flex flex-col gap-1.5', snapshot.status !== 'ok' && 'opacity-50')}
            >
              <div className="flex items-center gap-1.5">
                <span className="font-mono-theme text-[11px] font-[510] text-[var(--text-primary)]">
                  {PROVIDER_META[snapshot.provider].name}
                </span>
              </div>
              {accountWindows(snapshot).map(window => (
                <PopoverWindowRow
                  key={`${windowTagShort(window)}|${window.windowSeconds ?? ''}|${window.resetsAt ?? ''}`}
                  window={window}
                  nowMs={nowMs}
                />
              ))}
            </div>
          ))}
        </div>
      </div>
      {moreCount > 0 && (
        <div className="mt-2.5 font-mono-theme text-[10px] text-[var(--text-quaternary)]">
          {`+ ${moreCount} more`}
        </div>
      )}
    </div>
  )
}
