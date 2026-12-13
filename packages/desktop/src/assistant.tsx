import { AssistantPanel } from '@ohmyc/ui/components/assistant/assistant-panel'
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

export function Assistant() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <AssistantPanel />
      </ThemeProvider>
    </QueryClientProvider>
  )
}
