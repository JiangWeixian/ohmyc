import { snapshotRelease } from './update-state'
import { MarkdownRenderer } from '@/components/markdown-renderer'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import {
  NativeDialog,
  NativeDialogContent,
  NativeDialogDescription,
  NativeDialogFooter,
  NativeDialogHeader,
  NativeDialogTitle,
} from '@/components/uitripled/native-dialog'

import type { UpdateChannel, UpdateSnapshot } from './update-state'

interface UpdateDialogProperties {
  open: boolean
  snapshot: UpdateSnapshot | null
  commandError: string | null
  onOpenChange: (open: boolean) => void
  onCheck: () => void
  onSetChannel: (channel: UpdateChannel) => void
  onInstall: () => void
}

function isUpdateChannel(value: string): value is UpdateChannel {
  return value === 'stable' || value === 'canary'
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

function StatusText({ snapshot }: { snapshot: UpdateSnapshot }) {
  switch (snapshot.status) {
    case 'idle': {
      return <p>Check for a newer OhMyC release.</p>
    }
    case 'checking': {
      return <p role="status">Checking for updates…</p>
    }
    case 'upToDate': {
      return <p role="status">No newer {snapshot.channel === 'stable' ? 'Stable' : 'Canary'} release.</p>
    }
    case 'available': {
      return <p role="status">OhMyC {snapshot.release.version} is available. Downloading will start automatically.</p>
    }
    case 'downloading': {
      return <p role="status">Downloading OhMyC {snapshot.release.version}. It will not install until you confirm.</p>
    }
    case 'ready': {
      return <p role="status">OhMyC {snapshot.release.version} is downloaded and verified. Restart to install it.</p>
    }
    case 'installing': {
      return <p role="status">Installing OhMyC {snapshot.release.version}.</p>
    }
    case 'error': {
      return <p role="alert" className="text-red-400">{snapshot.message}</p>
    }
  }
}

export function UpdateDialog({
  open,
  snapshot,
  commandError,
  onOpenChange,
  onCheck,
  onSetChannel,
  onInstall,
}: UpdateDialogProperties) {
  const busy = snapshot?.status === 'checking'
    || snapshot?.status === 'downloading'
    || snapshot?.status === 'installing'
  const release = snapshot ? snapshotRelease(snapshot) : undefined
  const knownProgress = snapshot?.status === 'downloading'
    && snapshot.progress.totalBytes !== undefined
    && snapshot.progress.totalBytes > 0

  return (
    <NativeDialog open={open} onOpenChange={onOpenChange}>
      <NativeDialogContent className="max-h-[calc(100dvh-32px)] w-[calc(100vw-32px)] max-w-[560px] overflow-y-auto border-[var(--border-default)] bg-[var(--surface-overlay)] text-[var(--text-primary)]">
        <NativeDialogHeader>
          <NativeDialogTitle>Updates</NativeDialogTitle>
          <NativeDialogDescription className="text-[var(--text-secondary)]">
            {snapshot ? `OhMyC ${snapshot.currentVersion}` : 'Loading update status…'}
          </NativeDialogDescription>
        </NativeDialogHeader>

        {snapshot && (
          <label className="flex items-center justify-between gap-4 text-sm text-[var(--text-secondary)]">
            Update channel
            <Select
              value={snapshot.channel}
              disabled={busy}
              onValueChange={(channel) => {
                if (isUpdateChannel(channel)) {
                  onSetChannel(channel)
                }
              }}
            >
              <SelectTrigger
                aria-label="Update channel"
                className="w-[110px] border-[var(--border-default)] bg-[var(--surface-base)] text-[var(--text-primary)]"
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent className="border-[var(--border-default)] bg-[var(--surface-overlay)] text-[var(--text-primary)]">
                <SelectItem value="stable">Stable</SelectItem>
                <SelectItem value="canary">Canary</SelectItem>
              </SelectContent>
            </Select>
          </label>
        )}

        <div className="space-y-3 text-sm text-[var(--text-secondary)]">
          {snapshot && <StatusText snapshot={snapshot} />}
          {commandError && <p role="alert" className="text-red-400">{commandError}</p>}

          {snapshot?.status === 'downloading' && (
            <div className="space-y-2">
              <progress
                aria-label="Download progress"
                className="h-2 w-full overflow-hidden rounded-full accent-[var(--text-primary)]"
                max={knownProgress ? snapshot.progress.totalBytes : undefined}
                value={knownProgress ? snapshot.progress.downloadedBytes : undefined}
              />
              <p className="text-xs text-[var(--text-tertiary)]">
                {knownProgress
                  ? `${formatBytes(snapshot.progress.downloadedBytes)} of ${formatBytes(snapshot.progress.totalBytes!)}`
                  : `${formatBytes(snapshot.progress.downloadedBytes)} downloaded`}
              </p>
            </div>
          )}

          {release?.notes.trim() && (
            <div className="max-h-56 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--surface-base)]/50 p-3">
              <MarkdownRenderer content={release.notes} className="text-[var(--text-secondary)]" />
            </div>
          )}
        </div>

        <NativeDialogFooter className="[&_button]:w-full sm:[&_button]:w-auto">
          <button
            type="button"
            onClick={() => onOpenChange(false)}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            Later
          </button>
          {snapshot && ['idle', 'upToDate', 'error'].includes(snapshot.status) && (
            <button
              type="button"
              onClick={onCheck}
              className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              {snapshot.status === 'error' ? 'Retry' : 'Check for Updates'}
            </button>
          )}
          {snapshot?.status === 'ready' && (
            <button
              type="button"
              onClick={onInstall}
              className="rounded-[var(--radius-md)] bg-[var(--text-primary)] px-3 py-2 text-sm font-medium text-[var(--surface-base)] hover:opacity-90"
            >
              Restart and Install Update
            </button>
          )}
        </NativeDialogFooter>
      </NativeDialogContent>
    </NativeDialog>
  )
}
