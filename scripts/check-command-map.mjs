import { readFileSync } from 'node:fs'

const root = new URL('..', import.meta.url)
const main = readFileSync(new URL('packages/desktop/src-tauri/src/main.rs', root), 'utf8')
const commandsSource = readFileSync(new URL('packages/shared/src/commands.ts', root), 'utf8')
const allowlist = new Set(['open_main_window', 'hide_popover', 'set_popover_height'])
const handlerBlock = main.match(/tauri::generate_handler!\[([\s\S]*?)\]/)?.[1]
if (!handlerBlock) {
  throw new Error('could not locate tauri::generate_handler!')
}

const rustCommands = new Set()
for (const line of handlerBlock.split('\n')) {
  const match = line.match(/^\s*(?:[\w]+::)*([a-z_][a-z0-9_]*)\s*,/)
  if (match) {
    rustCommands.add(match[1])
  }
}
const mappedCommands = new Set(
  [...commandsSource.matchAll(/'([a-z_]+\.[a-z_]+)'\s*:\s*\{/g)].map(match => match[1]),
)
const wireFor = name => name.replace(/_/, '.')
const missing = [...rustCommands].filter(name => !allowlist.has(name) && !mappedCommands.has(wireFor(name)))
const unexpected = [...mappedCommands].filter(wire => !rustCommands.has(wire.replace(/\./g, '_')))

if (missing.length || unexpected.length) {
  if (missing.length) {
    console.error(`missing CommandMap entries: ${missing.map(wireFor).join(', ')}`)
  }
  if (unexpected.length) {
    console.error(`CommandMap entries without Rust commands: ${unexpected.join(', ')}`)
  }
  process.exit(1)
}

console.log(`command map covers ${mappedCommands.size} commands; ${allowlist.size} window-only commands allowlisted`)
