import { createContext, useContext } from 'react'

export const TimelineContext = createContext<(() => void) | null>(null)

export function useTimelinePlugin() {
  return useContext(TimelineContext)
}
