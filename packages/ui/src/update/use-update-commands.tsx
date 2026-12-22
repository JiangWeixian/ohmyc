import {
  Check,
  Download,
  RefreshCw,
  RotateCw,
} from 'lucide-react'
import { useMemo } from 'react'

import { useUpdate } from './update-provider'

import type { CommandItem } from '@/components/command-palette'

export function useUpdateCommands(): CommandItem[] {
  const { envelope, check, setChannel, openDialog } = useUpdate()

  return useMemo<CommandItem[]>(() => {
    const snapshot = envelope?.snapshot
    const commands: CommandItem[] = [
      {
        id: 'update-check',
        label: 'Check for Updates',
        category: 'Updates',
        icon: <RefreshCw size={15} />,
        action: check,
      },
      ...(['stable', 'canary'] as const).map(channel => ({
        id: `update-channel-${channel}`,
        label: `Update Channel: ${channel === 'stable' ? 'Stable' : 'Canary'}`,
        category: 'Updates',
        icon: snapshot?.channel === channel ? <Check size={15} /> : undefined,
        action: () => setChannel(channel),
      })),
    ]

    if (snapshot && ['available', 'downloading', 'ready', 'installing'].includes(snapshot.status)) {
      commands.push({
        id: 'update-view',
        label: 'View Update',
        category: 'Updates',
        icon: <Download size={15} />,
        action: openDialog,
      })
    }
    if (snapshot?.status === 'ready') {
      commands.push({
        id: 'update-install-restart',
        label: 'Restart and Install Update',
        category: 'Updates',
        icon: <RotateCw size={15} />,
        action: openDialog,
      })
    }
    return commands
  }, [envelope, check, setChannel, openDialog])
}
