import {
  Check,
  Download,
  Package,
  RefreshCw,
  RotateCw,
} from 'lucide-react'
import { useMemo } from 'react'

import { useUpdate } from './update-provider'
import { useTimelinePlugin } from './use-timeline-plugin'

import type { CommandItem } from '@/components/command-palette'

export function useUpdateCommands(): CommandItem[] {
  const openTimeline = useTimelinePlugin()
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
      {
        id: 'update-timeline',
        label: 'Timeline plugin',
        category: 'Updates',
        icon: <Package size={15} />,
        action: () => openTimeline?.(),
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
  }, [envelope, check, setChannel, openDialog, openTimeline])
}
