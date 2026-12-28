import { AssistantPanel } from '@ohmyc/ui/components/assistant/assistant-panel'
import { useAppSettings } from '@ohmyc/ui/hooks/use-app-settings'
import { ThemeProvider } from '@ohmyc/ui/theme/theme-provider'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'

// The assistant window owns its own client, like the popover.
const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      refetchOnWindowFocus: false,
      staleTime: 30_000,
    },
  },
})

function Panel() {
  const { data } = useAppSettings()
  return (
    <AssistantPanel
      keyDisplay={data?.assistantEnabled.value ? data.assistantKeyDisplay : 'off'}
      keyAppearance={data?.assistantKeyAppearance}
      mouseClicks={data?.assistantMouseClicks}
      globalKeys={data?.assistantGlobalKeys}
    />
  )
}

export function Assistant() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <Panel />
      </ThemeProvider>
    </QueryClientProvider>
  )
}
