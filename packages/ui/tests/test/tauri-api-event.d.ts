import '@tauri-apps/api/event'

declare module '@tauri-apps/api/event' {
  export function __emitForTests(event: string, payload: unknown): void
  export function __listenerCountForTests(event: string): number
  export function __resetListenersForTests(): void
}
