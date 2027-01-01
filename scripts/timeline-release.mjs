import { createHash } from 'node:crypto'
import { lstatSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const lockFile = new URL('./timeline-release.json', import.meta.url)
const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const json = value => Buffer.from(JSON.stringify(value))
const runtime = [
  '.antigravity-plugin/plugin.json', '.codex-plugin/plugin.json',
  'assets/icon.png', 'assets/logo.png', 'hooks.json', 'hooks/hooks.json',
  'hooks/codex/ingest.sh', 'hooks/shared/ingest-stop.sh', 'hooks/shared/ingest-event.sh', 'hooks/shared/transcript.sh',
  'index.js', 'tui.js', 'dist/index.js', 'dist/tui.js', 'dist/ingest.mjs', 'dist/codex/assistant.mjs',
  'dist/maintenance.mjs', 'dist/usage-ledger.mjs',
]

function digest(files, windows = false) {
  return sha(json(Object.keys(files).sort().map(name => {
    const [exec, bytes] = files[name]
    return [name, !windows && exec, sha(Buffer.from(bytes, 'base64'))]
  })))
}

export function legacy(root) {
  const files = {}
  for (const path of readdirSync(root, { recursive: true })) {
    const meta = lstatSync(join(root, path))
    if (meta.isDirectory()) continue
    if (!meta.isFile()) throw new Error(`Unsupported file ${path}`)
    files[path.replaceAll('\\', '/')] = [Boolean(meta.mode & 0o111), readFileSync(join(root, path), 'base64')]
  }
  return { files: Object.keys(files).length, unix: digest(files), windows: digest(files, true) }
}

export function bundle(root, version) {
  const pkg = JSON.parse(readFileSync(join(root, 'package.json')))
  if (pkg.name !== '@ohmyc/timeline-plugin' || pkg.version !== version || !/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error('Expected the pinned Timeline package')
  }
  if (Object.keys(pkg.dependencies ?? {}).length || Object.keys(pkg.optionalDependencies ?? {}).length
    || Object.keys(pkg.peerDependencies ?? {}).some(key => !pkg.peerDependenciesMeta?.[key]?.optional)) {
    throw new Error('Timeline requires external runtime dependencies. Verify an offline build before packaging.')
  }
  const files = {}
  for (const name of runtime) {
    const path = join(root, name)
    if (!lstatSync(path).isFile()) throw new Error(`Missing ${name}`)
    const exec = name.endsWith('.sh') && name !== 'hooks/shared/transcript.sh'
      || ['dist/ingest.mjs', 'dist/usage-ledger.mjs'].includes(name)
    files[name] = [exec, readFileSync(path, 'base64')]
  }
  for (const path of ['dist/ingest.mjs', 'dist/codex/assistant.mjs', 'dist/index.js']) {
    const data = Buffer.from(files[path][1], 'base64').toString()
    for (const field of ['replyPreview', 'installationId', '.ohmyc-build.json']) {
      if (!data.includes(field)) throw new Error(`${path} lacks ${field}`)
    }
  }
  for (const name of runtime.filter(path => path.endsWith('/plugin.json'))) {
    const manifest = JSON.parse(Buffer.from(files[name][1], 'base64'))
    if (manifest.version.split('+')[0] !== version) throw new Error(`Wrong version in ${name}`)
  }
  const { name, type, main, exports, engines } = pkg
  files['package.json'] = [false, json({ name, version, type, main, exports, engines }).toString('base64')]
  const fingerprint = digest(files)
  const buildId = `${version.replaceAll('.', '-')}-${fingerprint.slice(0, 12)}`
  const codex = JSON.parse(Buffer.from(files['.codex-plugin/plugin.json'][1], 'base64'))
  codex.version = `${version}+ohmyc.${fingerprint.slice(0, 12)}`
  files['.codex-plugin/plugin.json'] = [false, json(codex).toString('base64')]
  files['.ohmyc-build.json'] = [false, json({ buildId }).toString('base64')]
  const marketplace = { name: 'ohmyc', plugins: [{
    name: 'timeline', source: { source: 'local', path: './plugins/timeline' },
    policy: { installation: 'AVAILABLE', authentication: 'ON_INSTALL' }, category: 'Productivity',
  }] }
  const tree = { '.agents/plugins/marketplace.json': [false, json(marketplace).toString('base64')] }
  for (const [path, value] of Object.entries(files)) tree[`plugins/timeline/${path}`] = value
  return { fingerprint, buildId, files, tree }
}

export function prepare(root, out, app, channel, windows = process.platform === 'win32', gitRoot) {
  const lock = JSON.parse(readFileSync(lockFile))
  const { fingerprint, buildId, files, tree } = bundle(root, lock.version)
  if (fingerprint !== lock.fingerprint) throw new Error('Timeline runtime differs from the reviewed build')
  if (!/^\d+\.\d+\.\d+(-canary\.\d+)?$/.test(app) || channel !== (app.includes('-canary.') ? 'canary' : 'stable')) {
    throw new Error('Invalid desktop version or channel')
  }
  const platform = windows ? 'windows' : 'unix'
  const known = Object.values(lock.legacy).map(row => row[platform])
  known.push(legacy(root)[platform])
  if (gitRoot) {
    if (bundle(gitRoot, lock.version).fingerprint !== fingerprint) throw new Error('Timeline Git and npm runtimes differ')
    known.push(legacy(gitRoot)[platform])
  }
  const artifact = json(tree)
  const manifest = {
    app, channel, hosts: ['codex', 'opencode', 'antigravity'], version: lock.version, buildId,
    compatible: lock.compatible, capabilities: ['replyPreview', 'installationId'],
    legacy: [...new Set(known)],
    digest: digest(files, windows), marketDigest: digest(tree, windows), artifact: sha(artifact),
  }
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, 'timeline.files'), artifact)
  writeFileSync(join(out, 'timeline.json'), json(manifest))
}

if (fileURLToPath(import.meta.url) === process.argv[1]) {
  const [, , action, root, out, app, channel, gitRoot] = process.argv
  if (action === 'legacy') console.log(JSON.stringify(legacy(root)))
  else if (action === 'fingerprint') console.log(bundle(root, JSON.parse(readFileSync(join(root, 'package.json'))).version).fingerprint)
  else if (action === 'verify-legacy') {
    const row = JSON.parse(readFileSync(lockFile)).legacy[out]
    const actual = legacy(root)
    const platform = process.platform === 'win32' ? 'windows' : 'unix'
    if (row.files !== actual.files || row[platform] !== actual[platform]) throw new Error('Legacy Timeline manifest mismatch')
  }
  else if (action === 'prepare') prepare(root, out, app, channel, undefined, gitRoot)
  else throw new Error('Use legacy, fingerprint or prepare')
}
