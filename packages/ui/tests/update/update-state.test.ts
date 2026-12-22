import {
  describe,
  expect,
  it,
} from 'vitest'

import { initialUpdateUiState, updateReducer } from '@/update/update-state'

import type {
  ReleaseInfo,
  UpdateEnvelope,
  UpdateSnapshot,
} from '@/update/update-state'

const release: ReleaseInfo = { version: '0.2.1-canary.8', notes: '## Changes' }

function envelope(revision: number, snapshot: UpdateSnapshot): UpdateEnvelope {
  return { revision, snapshot }
}

function releaseSnapshot(status: 'available' | 'installing' | 'ready'): UpdateSnapshot {
  return { status, channel: 'canary', currentVersion: '0.2.0', release }
}

describe('updateReducer', () => {
  it('projects checking through download and installation without losing release data', () => {
    const snapshots: UpdateSnapshot[] = [
      { status: 'checking', channel: 'canary', currentVersion: '0.2.0', reason: 'manual' },
      releaseSnapshot('available'),
      {
        status: 'downloading',
        channel: 'canary',
        currentVersion: '0.2.0',
        release,
        progress: { downloadedBytes: 256, totalBytes: 1024 },
      },
      releaseSnapshot('ready'),
      releaseSnapshot('installing'),
    ]

    let state = initialUpdateUiState
    for (const [index, snapshot] of snapshots.entries()) {
      state = updateReducer(state, { type: 'snapshot', envelope: envelope(index + 1, snapshot) })
    }

    expect(state.envelope?.snapshot).toEqual(releaseSnapshot('installing'))
    expect(state.envelope?.revision).toBe(5)
  })

  it('rejects stale initial reads raced against newer events', () => {
    const current = updateReducer(initialUpdateUiState, {
      type: 'snapshot',
      envelope: envelope(8, releaseSnapshot('ready')),
    })
    const stale = updateReducer(current, {
      type: 'snapshot',
      envelope: envelope(7, { status: 'idle', channel: 'stable', currentVersion: '0.2.0' }),
    })

    expect(stale).toBe(current)
    expect(stale.envelope?.snapshot.status).toBe('ready')
  })

  it('represents unknown download totals and cumulative bytes', () => {
    const state = updateReducer(initialUpdateUiState, {
      type: 'snapshot',
      envelope: envelope(1, {
        status: 'downloading',
        channel: 'stable',
        currentVersion: '0.2.0',
        release,
        progress: { downloadedBytes: 128 },
      }),
    })

    expect(state.envelope?.snapshot).toMatchObject({
      status: 'downloading',
      progress: { downloadedBytes: 128 },
    })
    expect(state.envelope?.snapshot.status === 'downloading'
      && state.envelope.snapshot.progress.totalBytes).toBeUndefined()
  })

  it('records one ready notice per version', () => {
    const first = updateReducer(initialUpdateUiState, {
      type: 'snapshot',
      envelope: envelope(1, releaseSnapshot('ready')),
    })
    const repeated = updateReducer(first, {
      type: 'snapshot',
      envelope: envelope(2, releaseSnapshot('ready')),
    })

    expect(first.readyNotice).toEqual(release)
    expect(first.notifiedVersions).toEqual([release.version])
    expect(repeated.readyNotice).toBe(first.readyNotice)
    expect(repeated.notifiedVersions).toEqual([release.version])
  })

  it('opens and closes the dialog without changing the snapshot', () => {
    const withSnapshot = updateReducer(initialUpdateUiState, {
      type: 'snapshot',
      envelope: envelope(1, releaseSnapshot('ready')),
    })
    const opened = updateReducer(withSnapshot, { type: 'openDialog' })
    const closed = updateReducer(opened, { type: 'closeDialog' })

    expect(opened.dialogOpen).toBe(true)
    expect(closed.dialogOpen).toBe(false)
    expect(closed.envelope).toBe(withSnapshot.envelope)
  })
})
