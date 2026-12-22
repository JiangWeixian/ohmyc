import type {
  ReleaseInfo,
  UpdateEnvelope,
  UpdateSnapshot,
} from '@ohmyc/shared'

export type { ReleaseInfo, UpdateChannel, UpdateEnvelope, UpdateSnapshot } from '@ohmyc/shared'

export interface UpdateUiState {
  envelope: UpdateEnvelope | null
  dialogOpen: boolean
  commandError: string | null
  readyNotice: ReleaseInfo | null
  notifiedVersions: readonly string[]
}

export type UpdateAction
  = { type: 'closeDialog' } | { type: 'commandError'; message: string | null } | { type: 'openDialog' } | { type: 'snapshot'; envelope: UpdateEnvelope }

export const initialUpdateUiState: UpdateUiState = {
  envelope: null,
  dialogOpen: false,
  commandError: null,
  readyNotice: null,
  notifiedVersions: [],
}

export function updateReducer(state: UpdateUiState, action: UpdateAction): UpdateUiState {
  switch (action.type) {
    case 'snapshot': {
      if (state.envelope && action.envelope.revision <= state.envelope.revision) {
        return state
      }
      const { snapshot } = action.envelope
      if (snapshot.status !== 'ready' || state.notifiedVersions.includes(snapshot.release.version)) {
        return { ...state, envelope: action.envelope, commandError: null }
      }
      return {
        ...state,
        envelope: action.envelope,
        commandError: null,
        readyNotice: snapshot.release,
        notifiedVersions: [...state.notifiedVersions, snapshot.release.version],
      }
    }
    case 'openDialog': {
      return { ...state, dialogOpen: true, commandError: null }
    }
    case 'closeDialog': {
      return { ...state, dialogOpen: false, commandError: null }
    }
    case 'commandError': {
      return { ...state, commandError: action.message }
    }
  }
}

export function snapshotRelease(snapshot: UpdateSnapshot): ReleaseInfo | undefined {
  return 'release' in snapshot ? snapshot.release : undefined
}
