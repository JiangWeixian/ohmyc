#!/usr/bin/env node
import { readFileSync } from 'node:fs'

const root = new URL('..', import.meta.url)
const main = readFileSync(new URL('packages/desktop/src-tauri/src/main.rs', root), 'utf8')
const commandsSource = readFileSync(new URL('packages/ui/src/ipc/commands.ts', root), 'utf8')
const allowlist = new Set(['open_main_window', 'hide_popover', 'set_popover_height'])
const handlerBlock = main.match(/tauri::generate_handler!\[([\s\S]*?)\]/)?.[1]
if (!handlerBlock) {
  throw new Error('could not locate tauri::generate_handler!')
}

const rustCommands = new Set()
for (const line of handlerBlock.split('\n')) {
  const match = line.match(/^\s*(?:\w+::)*([a-z_][a-z0-9_]*)\s*,/)
  if (match) {
    rustCommands.add(match[1])
  }
}
const mappedCommands = new Set(
  [...commandsSource.matchAll(/'([a-z_]+\.[a-z_]+)'\s*:\s*\{/g)].map(match => match[1]),
)
const wireFor = name => name.replace(/_/, '.')
const missing = [...rustCommands].filter(name => !allowlist.has(name) && !mappedCommands.has(wireFor(name)))
const unexpected = [...mappedCommands].filter(wire => !rustCommands.has(wire.replaceAll('.', '_')))

if (missing.length > 0 || unexpected.length > 0) {
  if (missing.length > 0) {
    console.error(`missing CommandMap entries: ${missing.map(name => wireFor(name)).join(', ')}`)
  }
  if (unexpected.length > 0) {
    console.error(`CommandMap entries without Rust commands: ${unexpected.join(', ')}`)
  }
  process.exit(1)
}

// The panel uses flat named arguments. Tauri injects AppHandle and exposes
// the remaining Rust parameters as camelCase keys, including optional ones.
const assistant = readFileSync(new URL('packages/desktop/src-tauri/src/api/assistant.rs', root), 'utf8')
const signatures = new Map(
  [...assistant.matchAll(/\bfn\s+(assistant_\w+)\s*\(([^)]*)\)/g)].map(([, name, args]) => [name, args]),
)
const argumentTypes = new Map(
  [...commandsSource.matchAll(/'(assistant\.\w+)'\s*:\s*\{\s*args:\s*(Record<string,\s*never>|\{[^}]*\})/g)]
    .map(([, wire, args]) => [wire, args]),
)
for (const name of rustCommands) {
  if (!name.startsWith('assistant_')) {
    continue
  }
  const wire = wireFor(name)
  const params = signatures.get(name)
  const args = argumentTypes.get(wire)
  if (params === undefined || args === undefined) {
    throw new Error(`could not read arguments for ${wire}`)
  }
  const rustKeys = [...params.matchAll(/(\w+)\s*:\s*(\w+)/g)]
    .filter(match => match[2] !== 'AppHandle')
    .map(([, key, type]) => key.replaceAll(/_([a-z])/g, (_, c) => c.toUpperCase()) + (type === 'Option' ? '?' : ''))
    .toSorted().join(', ')
  const tsKeys = [...args.matchAll(/(\w+\??)\s*:/g)].map(([, key]) => key)
    .toSorted().join(', ')
  if (rustKeys !== tsKeys) {
    throw new Error(`${wire} arguments differ: Rust [${rustKeys}], CommandMap [${tsKeys}]`)
  }
}

console.log(`command map covers ${mappedCommands.size} commands; ${allowlist.size} window-only commands allowlisted`)
