import type { CommandMap, CommandName } from '@ohmyc/shared'
import type { Transport } from '../transport'

type Handler<K extends CommandName> = (args: CommandMap[K]['args']) => Promise<CommandMap[K]['result']>
type AnyHandler = (args: CommandMap[CommandName]['args']) => Promise<CommandMap[CommandName]['result']>

const handlers = new Map<CommandName, AnyHandler>()

export function setMockHandler<K extends CommandName>(wire: K, handler: Handler<K>): void {
  handlers.set(wire, handler as AnyHandler)
}

export function resetMock(): void {
  handlers.clear()
}

export const mockTransport: Transport = async (wire, args) => {
  const handler = handlers.get(wire)
  if (!handler) {
    throw { code: 'Internal', message: `no mock handler registered for '${wire}'` }
  }
  try {
    return await handler(args)
  }
  catch (err) {
    if (err && typeof err === 'object' && 'code' in err) {
      const e = err as { code: string, message?: string, detail?: unknown }
      throw { code: e.code, message: e.message ?? '', detail: e.detail }
    }
    throw { code: 'Internal', message: err instanceof Error ? err.message : String(err) }
  }
}
