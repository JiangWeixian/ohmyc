import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useReducer,
} from 'react'
import { toast } from 'sonner'

import { request } from '../lib/transport'
import { TimelinePluginProvider } from './timeline-plugin'
import { UpdateDialog } from './update-dialog'
import { initialUpdateUiState, updateReducer } from './update-state'

import type { ReactNode } from 'react'
import type { UpdateChannel, UpdateEnvelope } from './update-state'

interface UpdateContextValue {
  envelope: UpdateEnvelope | null
  dialogOpen: boolean
  commandError: string | null
  check: () => Promise<void>
  setChannel: (channel: UpdateChannel) => Promise<void>
  installAndRestart: () => Promise<void>
  openDialog: () => void
  closeDialog: () => void
}

const UpdateContext = createContext<UpdateContextValue | null>(null)

function commandErrorMessage(error: unknown): string {
  if (error && typeof error === 'object' && 'message' in error && typeof error.message === 'string') {
    return error.message
  }
  return String(error)
}

export function UpdateProvider({ children }: { children: ReactNode }) {
  const [state, dispatch] = useReducer(updateReducer, initialUpdateUiState)

  useEffect(() => {
    let cancelled = false
    let unlisten: (() => void) | null = null

    void (async () => {
      try {
        const { subscribe } = await import('../lib/tauri-event-bridge')
        const off = await subscribe<UpdateEnvelope>('update:changed', (envelope) => {
          if (!cancelled) {
            dispatch({ type: 'snapshot', envelope })
          }
        })
        if (cancelled) {
          off()
          return
        }
        unlisten = off
      } catch {
        // Web and Storybook have no native event bridge. The transport can still
        // provide snapshots, and no updater plugin is exposed to the frontend.
      }

      try {
        const envelope = await request('update.get_state', {})
        if (!cancelled && envelope) {
          dispatch({ type: 'snapshot', envelope })
        }
      } catch {}
    })()

    return () => {
      cancelled = true
      unlisten?.()
    }
  }, [])

  useEffect(() => {
    if (!state.readyNotice) {
      return
    }
    toast(`OhMyC ${state.readyNotice.version} is ready`, {
      description: 'The update is verified. Open Updates to review and restart.',
      action: {
        label: 'View Update',
        onClick: () => dispatch({ type: 'openDialog' }),
      },
    })
  }, [state.readyNotice])

  const check = useCallback(async () => {
    dispatch({ type: 'openDialog' })
    try {
      const envelope = await request('update.check', {})
      dispatch({ type: 'snapshot', envelope })
    } catch (error) {
      dispatch({ type: 'commandError', message: commandErrorMessage(error) })
    }
  }, [])

  const setChannel = useCallback(async (channel: UpdateChannel) => {
    dispatch({ type: 'openDialog' })
    try {
      const envelope = await request('update.set_channel', { channel })
      dispatch({ type: 'snapshot', envelope })
    } catch (error) {
      dispatch({ type: 'commandError', message: commandErrorMessage(error) })
    }
  }, [])

  const installAndRestart = useCallback(async () => {
    try {
      await request('update.install_and_restart', {})
    } catch (error) {
      dispatch({ type: 'commandError', message: commandErrorMessage(error) })
    }
  }, [])

  const openDialog = useCallback(() => dispatch({ type: 'openDialog' }), [])
  const closeDialog = useCallback(() => dispatch({ type: 'closeDialog' }), [])
  const value = useMemo<UpdateContextValue>(() => ({
    envelope: state.envelope,
    dialogOpen: state.dialogOpen,
    commandError: state.commandError,
    check,
    setChannel,
    installAndRestart,
    openDialog,
    closeDialog,
  }), [state.envelope, state.dialogOpen, state.commandError, check, setChannel, installAndRestart, openDialog, closeDialog])

  return (
    <UpdateContext.Provider value={value}>
      <TimelinePluginProvider suspended={state.dialogOpen}>
        {children}
      </TimelinePluginProvider>
      <UpdateDialog
        open={state.dialogOpen}
        snapshot={state.envelope?.snapshot ?? null}
        commandError={state.commandError}
        onOpenChange={open => open ? openDialog() : closeDialog()}
        onCheck={check}
        onSetChannel={setChannel}
        onInstall={installAndRestart}
      />
    </UpdateContext.Provider>
  )
}

// eslint-disable-next-line react-refresh/only-export-components
export function useUpdate(): UpdateContextValue {
  const context = useContext(UpdateContext)
  if (!context) {
    throw new Error('useUpdate must be used within UpdateProvider')
  }
  return context
}
