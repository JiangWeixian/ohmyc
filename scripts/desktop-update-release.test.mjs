import assert from 'node:assert/strict'
import {
  mkdir,
  mkdtemp,
  readFile,
  rm,
  writeFile,
} from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { test } from 'node:test'

import {
  applyBundleVersion,
  assertFeedCandidate,
  buildManifest,
  collectArtifacts,
  compareReleaseVersions,
  GitHubPublisher,
  parseReleaseVersion,
  publishCandidate,
  resolveIdentity,
} from './desktop-update-release.mjs'

const identity = {
  mode: 'canary',
  channel: 'canary',
  version: '0.2.1-canary.42',
  tag: 'v0.2.1-canary.42',
  ref: 'abc123',
  prerelease: true,
  releaseName: 'OhMyC v0.2.1-canary.42',
}

function updaterSignature(version) {
  const envelope = `untrusted comment: signature from tauri secret key\nc2lnbmF0dXJl\ntrusted comment: timestamp:1780000000 version:${version}\nZ2xvYmFs\n`
  return Buffer.from(envelope, 'utf8').toString('base64')
}

async function fixture(t, version = identity.version, msiVersion = version) {
  const directory = await mkdtemp(path.join(tmpdir(), 'ohmyc-release-'))
  t.after(() => rm(directory, { recursive: true, force: true }))
  const files = {
    [`OhMyC_${version}_aarch64.dmg`]: 'dmg',
    [`OhMyC_${version}_aarch64.app.tar.gz`]: 'mac package',
    [`OhMyC_${version}_aarch64.app.tar.gz.sig`]: updaterSignature(version),
    [`OhMyC_${version}_x64-setup.exe`]: 'windows package',
    [`OhMyC_${version}_x64-setup.exe.sig`]: updaterSignature(version),
    [`OhMyC_${msiVersion}_x64_en-US.msi`]: 'msi',
  }
  for (const [name, contents] of Object.entries(files)) {
    await writeFile(path.join(directory, name), contents)
  }
  return directory
}

function workflowExpression(expression) {
  return `\${{ ${expression} }}`
}

function unexpectedIo(state) {
  const record = () => {
    state.invoked = true
  }
  return new Proxy({}, {
    get() {
      return record
    },
  })
}

function currentFeed(version = identity.version) {
  return {
    version,
    notes: 'Existing notes',
    pub_date: '2026-12-06T12:00:00Z',
    platforms: {
      'darwin-aarch64': { signature: 'old mac', url: 'https://example.test/mac' },
      'windows-x86_64': { signature: 'old windows', url: 'https://example.test/windows' },
    },
  }
}

test('workflow triggers stable tags only and fetches main only for stable releases', async () => {
  const workflow = await readFile(new URL('../.github/workflows/build-desktop.yml', import.meta.url), 'utf8')
  const tagPatterns = workflow.match(/ {4}tags:\n(?: {6}- .+\n)+/)?.[0]
  assert.equal(tagPatterns, '    tags:\n      - "v[0-9]+.[0-9]+.[0-9]+"\n      - "!v*-*"\n')

  const fetchStep = workflow.match(/ {6}- name: Fetch main for stable validation\n(?: {8}.+\n)+/)?.[0]
  assert.ok(fetchStep)
  assert.ok(fetchStep.includes(
    `        if: ${workflowExpression("(github.event_name == 'push' && startsWith(github.ref, 'refs/tags/')) || (github.event_name == 'workflow_dispatch' && inputs.release_kind == 'official')")}\n`,
  ))
})

test('draft builds use a separate trust domain and production builds stage every updater artifact', async () => {
  const workflow = await readFile(new URL('../.github/workflows/build-desktop.yml', import.meta.url), 'utf8')
  const buildJob = workflow.match(/ {2}build:\n[\s\S]*?\n {2}publish:/)?.[0]
  const publishJob = workflow.match(/ {2}publish:\n[\s\S]*$/)?.[0]
  const buildStep = workflow.match(/ {6}- name: Build platform artifacts\n(?: {8}.+\n)+/)?.[0]
  const stagingStep = workflow.match(/ {6}- name: Stage release artifacts\n[\s\S]*? {6}- name: Upload release artifacts/)?.[0]

  const environment = workflowExpression("needs.prepare.outputs.mode == 'draft' && 'development' || 'production'")
  assert.ok(buildJob?.includes(`environment: ${environment}`))
  assert.ok(publishJob?.includes(`environment: ${environment}`))
  assert.ok(buildJob?.includes('bundles: app,dmg'))
  assert.ok(!buildStep?.includes('createUpdaterArtifacts'))
  assert.ok(!buildStep?.includes('uploadWorkflowArtifacts'))
  assert.ok(!buildStep?.includes('uploadUpdaterJson'))
  assert.ok(buildStep?.includes(`TAURI_SIGNING_PRIVATE_KEY: ${workflowExpression("needs.prepare.outputs.mode != 'draft' && secrets.TAURI_SIGNING_PRIVATE_KEY || ''")}`))
  assert.ok(!buildJob.split('    steps:')[0].includes('TAURI_SIGNING_PRIVATE_KEY'))
  assert.ok(stagingStep?.includes('release-artifacts'))
  assert.ok(stagingStep?.includes('macos/OhMyC.app.tar.gz'))
  assert.ok(stagingStep?.includes('macos/OhMyC.app.tar.gz.sig'))
  assert.ok(stagingStep?.includes('x64-setup.exe.sig'))
  assert.ok(workflow.includes('uses: actions/upload-artifact@v4'))
  assert.ok(workflow.includes('if-no-files-found: error'))
  assert.ok(publishJob?.includes(`ref: ${workflowExpression("needs.prepare.outputs.mode == 'draft' && 'develop' || needs.prepare.outputs.ref")}`))
  assert.ok(publishJob?.includes('package-manager-cache: false'))
  assert.ok(publishJob?.includes('merge-multiple: true'))
})

test('the desktop updater requires signatures bound to the manifest version', async () => {
  const config = JSON.parse(await readFile(new URL('../packages/desktop/src-tauri/tauri.conf.json', import.meta.url), 'utf8'))
  assert.equal(config.plugins.updater.requireSignedVersion, true)
})

test('restricted versions compare stable and numeric canary identities', () => {
  assert.equal(parseReleaseVersion('0.2.1').channel, 'stable')
  assert.equal(parseReleaseVersion('0.2.1-canary.42').canary, 42)
  assert.equal(compareReleaseVersions('0.2.1-canary.43', '0.2.1-canary.42'), 1)
  assert.equal(compareReleaseVersions('0.2.1', '0.2.1-canary.99'), 1)
  assert.throws(() => parseReleaseVersion('0.2.1-rc.1'))
  assert.throws(() => parseReleaseVersion('0.2.1-canary.042'))
  assert.throws(() => parseReleaseVersion('v0.2.1'))
})

test('consecutive workflow runs increase canaries and a formal tag advances the core', () => {
  const common = { mode: 'canary', baseVersion: '0.2.0', formalTags: [], ref: 'abc' }
  const first = resolveIdentity({ ...common, runNumber: '41' })
  const second = resolveIdentity({ ...common, runNumber: '42' })
  assert.equal(first.version, '0.2.0-canary.41')
  assert.equal(second.version, '0.2.0-canary.42')
  assert.equal(compareReleaseVersions(second.version, first.version), 1)

  const afterStable = resolveIdentity({
    ...common,
    runNumber: '43',
    formalTags: ['v0.1.9', 'v0.2.0', 'v0.2.0-rc.1'],
  })
  assert.equal(afterStable.version, '0.2.1-canary.43')
})

test('stable identities accept only formal tags contained in main', () => {
  assert.equal(resolveIdentity({ mode: 'stable', inputTag: 'v0.2.0', mainContains: true }).version, '0.2.0')
  assert.throws(() => resolveIdentity({ mode: 'stable', inputTag: 'v0.2.0-rc.1', mainContains: true }))
  assert.throws(() => resolveIdentity({ mode: 'stable', inputTag: 'v0.2.0', mainContains: false }), /origin\/main/)
})

test('draft identity retains the fixed per-branch slot', () => {
  const draft = resolveIdentity({ mode: 'draft', branch: 'Hotfix/Geek Design', ref: 'abc' })
  assert.equal(draft.tag, 'v0.0.0-draft-hotfix-geek-design')
  assert.equal(draft.channel, 'draft')
  assert.equal(draft.prerelease, true)
})

test('Windows canary bundles keep SemVer for NSIS and use a numeric four-part MSI version', () => {
  const config = { version: '0.1.0', bundle: {} }
  applyBundleVersion(config, identity, 'Windows')

  assert.equal(config.version, '0.2.1-canary.42')
  assert.equal(config.bundle.createUpdaterArtifacts, true)
  assert.equal(config.bundle.windows.wix.version, '0.2.1.42')

  const draft = { version: '0.1.0', bundle: {} }
  applyBundleVersion(draft, { ...identity, mode: 'draft', version: '0.0.0-draft-test' }, 'Windows')
  assert.equal(draft.version, '0.0.0-1')
  assert.equal(draft.bundle.createUpdaterArtifacts, false)
  assert.equal(draft.bundle.windows, undefined)
})

test('artifact collection accepts the SemVer MSI source and preserves the numeric WiX version', async (t) => {
  const directory = await fixture(t, identity.version, identity.version)
  const files = await collectArtifacts(directory, identity)

  assert.equal(files.windowsInstaller.name, `OhMyC_${identity.version}_x64-setup.exe`)
  assert.equal(files.windowsMsi.name, `OhMyC_${identity.version}_x64_en-US.msi`)
  assert.equal(path.basename(files.windowsMsi.path), files.windowsMsi.name)
})

test('draft artifact collection requires only the three manual installers', async (t) => {
  const directory = await mkdtemp(path.join(tmpdir(), 'ohmyc-draft-artifacts-'))
  t.after(() => rm(directory, { recursive: true, force: true }))
  const draft = resolveIdentity({ mode: 'draft', branch: 'feature/test', ref: 'abc' })
  const manualFiles = [
    `OhMyC_${draft.version}_aarch64.dmg`,
    'OhMyC_0.0.0-1_x64-setup.exe',
    'OhMyC_0.0.0-1_x64_en-US.msi',
  ]
  for (const name of manualFiles) {
    await writeFile(path.join(directory, name), name)
  }

  const files = await collectArtifacts(directory, draft)
  assert.deepEqual(Object.keys(files), ['macDmg', 'windowsInstaller', 'windowsMsi'])
  assert.equal(files.windowsInstaller.name, `OhMyC_${draft.version}_x64-setup.exe`)
  assert.equal(files.windowsMsi.name, `OhMyC_${draft.version}_x64_en-US.msi`)
})

test('manifest embeds both signatures and immutable versioned asset URLs', async (t) => {
  const directory = await fixture(t)
  const files = await collectArtifacts(directory, identity)
  const manifest = await buildManifest({
    identity,
    files,
    notes: '## Changes',
    publishedAt: '2026-12-06T12:00:00Z',
    repository: 'JiangWeixian/ohmyc',
  })

  assert.equal(manifest.version, identity.version)
  assert.equal(manifest.platforms['darwin-aarch64'].signature, updaterSignature(identity.version).trim())
  assert.equal(manifest.platforms['windows-x86_64'].signature, updaterSignature(identity.version).trim())
  assert.equal(
    manifest.platforms['darwin-aarch64'].url,
    `https://github.com/JiangWeixian/ohmyc/releases/download/${identity.tag}/OhMyC_${identity.version}_aarch64.app.tar.gz`,
  )
  assert.ok(manifest.platforms['windows-x86_64'].url.includes(`/download/${identity.tag}/`))
})

test('artifact collection rejects missing and ambiguous platform packages', async (t) => {
  const missing = await fixture(t)
  await rm(path.join(missing, `OhMyC_${identity.version}_x64-setup.exe`))
  await assert.rejects(collectArtifacts(missing, identity), /Windows NSIS installer/)

  const ambiguous = await fixture(t)
  await mkdir(path.join(ambiguous, 'duplicate'))
  await writeFile(
    path.join(ambiguous, 'duplicate', `OhMyC_${identity.version}_aarch64.dmg`),
    'different dmg',
  )
  await assert.rejects(collectArtifacts(ambiguous, identity), /macOS DMG must have exactly one/)
})

test('artifact collection rejects empty and cross-release inputs', async (t) => {
  const empty = await fixture(t)
  await writeFile(path.join(empty, `OhMyC_${identity.version}_aarch64.dmg`), '')
  await assert.rejects(collectArtifacts(empty, identity), /macOS DMG is empty/)

  const wrong = await fixture(t, '0.2.1-canary.41')
  await assert.rejects(collectArtifacts(wrong, identity), /cross-release metadata/)
})

test('manifest rejects empty signatures, absent notes, and cross-channel identity', async (t) => {
  const directory = await fixture(t)
  const files = await collectArtifacts(directory, identity)
  await writeFile(files.macSignature.path, '  \n')
  await assert.rejects(buildManifest({
    identity,
    files,
    notes: 'Notes',
    publishedAt: '2026-12-06T12:00:00Z',
    repository: 'JiangWeixian/ohmyc',
  }), /signatures cannot be empty/)
  await writeFile(files.macSignature.path, updaterSignature(identity.version))

  await assert.rejects(buildManifest({
    identity,
    files,
    notes: '',
    publishedAt: '2026-12-06T12:00:00Z',
    repository: 'JiangWeixian/ohmyc',
  }), /notes are required/)

  await assert.rejects(buildManifest({
    identity: { ...identity, channel: 'stable' },
    files,
    notes: 'Notes',
    publishedAt: '2026-12-06T12:00:00Z',
    repository: 'JiangWeixian/ohmyc',
  }), /Cross-channel candidate/)
})

test('publication rejects legacy and cross-version signatures before any release mutation', async (t) => {
  const legacySignature = 'untrusted comment: signature from tauri secret key\nc2lnbmF0dXJl\ntrusted comment: timestamp:1780000000\nZ2xvYmFs\n'
  const invalidSignatures = [
    Buffer.from(legacySignature, 'utf8').toString('base64'),
    updaterSignature('0.2.1-canary.41'),
    updaterSignature(`${identity.version}.1`),
  ]

  for (const signature of invalidSignatures) {
    const directory = await fixture(t)
    await writeFile(path.join(directory, `OhMyC_${identity.version}_aarch64.app.tar.gz.sig`), signature)
    const state = { invoked: false }
    const io = unexpectedIo(state)

    await assert.rejects(
      publishCandidate({ identity, artifactsDir: directory, repository: 'JiangWeixian/ohmyc', io }),
      new RegExp(`macOS updater signature does not embed exact candidate version ${identity.version.replaceAll('.', String.raw`\.`)}`),
    )
    assert.equal(state.invoked, false)
  }
})

test('publication rejects plaintext signature envelopes before any release mutation', async (t) => {
  const directory = await fixture(t)
  const plaintext = Buffer.from(updaterSignature(identity.version), 'base64').toString('utf8')
  await writeFile(path.join(directory, `OhMyC_${identity.version}_aarch64.app.tar.gz.sig`), plaintext)
  const state = { invoked: false }
  const io = unexpectedIo(state)

  await assert.rejects(
    publishCandidate({ identity, artifactsDir: directory, repository: 'JiangWeixian/ohmyc', io }),
    /macOS updater signature is not valid Base64/,
  )
  assert.equal(state.invoked, false)
})

test('feed gating rejects older candidates and cross-channel metadata', () => {
  assert.doesNotThrow(() => assertFeedCandidate(identity, currentFeed(identity.version)))
  assert.throws(
    () => assertFeedCandidate(identity, currentFeed('0.2.1-canary.43')),
    /Refusing to replace newer/,
  )
  assert.throws(() => assertFeedCandidate(identity, currentFeed('0.2.1')), /Cross-channel feed/)
  assert.throws(() => assertFeedCandidate(identity, { version: identity.version }), /no notes/)
})

test('publication explicitly clears stable prerelease state and retains canary prerelease state', async () => {
  const calls = []
  const publisher = new GitHubPublisher('JiangWeixian/ohmyc', tmpdir())
  publisher.gh = async (args) => {
    calls.push(args)
    return ''
  }
  publisher.viewRelease = async () => ({
    body: '## Changes',
    isDraft: false,
    publishedAt: '2026-12-06T12:00:00Z',
  })

  await publisher.publishRelease({ ...identity, prerelease: false })
  await publisher.publishRelease(identity)

  assert.deepEqual(
    calls.map(args => args.filter(arg => arg.startsWith('--prerelease'))),
    [['--prerelease=false'], ['--prerelease']],
  )
})

test('publication uploads and verifies versioned assets before replacing the feed', async (t) => {
  const directory = await fixture(t)
  const calls = []
  const io = {
    async readCurrentFeed() {
      calls.push('read')
      return { feed: null, recoverStaged: false }
    },
    async ensureRelease() {
      calls.push('ensure')
    },
    async uploadVersionedAssets() {
      calls.push('upload')
    },
    async publishRelease() {
      calls.push('publish')
      return { body: '## Changes', publishedAt: '2026-12-06T12:00:00Z' }
    },
    async verifyVersionedAssets() {
      calls.push('verify')
    },
    async replaceFeed() {
      calls.push('feed')
    },
  }

  await publishCandidate({ identity, artifactsDir: directory, repository: 'JiangWeixian/ohmyc', io })
  assert.deepEqual(calls, ['read', 'ensure', 'upload', 'publish', 'verify', 'feed'])
})

test('an incomplete matrix artifact set causes no publication or feed mutation', async (t) => {
  const directory = await fixture(t)
  await rm(path.join(directory, `OhMyC_${identity.version}_aarch64.app.tar.gz.sig`))
  const state = { invoked: false }
  const io = unexpectedIo(state)

  await assert.rejects(
    publishCandidate({ identity, artifactsDir: directory, repository: 'JiangWeixian/ohmyc', io }),
    /macOS updater signature/,
  )
  assert.equal(state.invoked, false)
})

test('an older finishing run causes no release or feed mutation', async (t) => {
  const directory = await fixture(t)
  const calls = []
  const io = {
    async readCurrentFeed() {
      calls.push('read')
      return { feed: currentFeed('0.2.1-canary.43'), recoverStaged: false }
    },
    async ensureRelease() {
      calls.push('ensure')
    },
  }

  await assert.rejects(
    publishCandidate({ identity, artifactsDir: directory, repository: 'JiangWeixian/ohmyc', io }),
    /Refusing to replace newer/,
  )
  assert.deepEqual(calls, ['read'])
})

test('an empty fixed release permits bootstrap but a missing established feed fails closed', async (t) => {
  const originalFetch = globalThis.fetch
  t.after(() => {
    globalThis.fetch = originalFetch
  })
  globalThis.fetch = async () => new Response(null, { status: 404 })

  const empty = new GitHubPublisher('JiangWeixian/ohmyc', tmpdir())
  empty.viewRelease = async () => ({ databaseId: 1 })
  empty.releaseAssets = async () => []
  assert.deepEqual(await empty.readCurrentFeed('canary'), { feed: null, recoverStaged: false })

  const missing = new GitHubPublisher('JiangWeixian/ohmyc', tmpdir())
  missing.viewRelease = async () => ({ databaseId: 1 })
  missing.releaseAssets = async () => [{ id: 2, name: 'latest.backup.json' }]
  await assert.rejects(missing.readCurrentFeed('canary'), /established canary feed is missing/)
})

test('a staged-only feed is read for recovery and version gating', async (t) => {
  const directory = await mkdtemp(path.join(tmpdir(), 'ohmyc-staged-feed-'))
  t.after(() => rm(directory, { recursive: true, force: true }))
  const originalFetch = globalThis.fetch
  t.after(() => {
    globalThis.fetch = originalFetch
  })
  globalThis.fetch = async () => new Response(null, { status: 404 })

  const stagedFeed = currentFeed('0.2.1-canary.41')
  const publisher = new GitHubPublisher('JiangWeixian/ohmyc', directory)
  publisher.viewRelease = async () => ({ databaseId: 1 })
  publisher.releaseAssets = async () => [{ id: 2, name: 'latest.next.json' }]
  publisher.downloadAsset = async (_tag, name, destination) => {
    await mkdir(destination, { recursive: true })
    const file = path.join(destination, name)
    await writeFile(file, JSON.stringify(stagedFeed))
    return file
  }

  assert.deepEqual(await publisher.readCurrentFeed('canary'), {
    feed: stagedFeed,
    recoverStaged: true,
  })
})

test('a failed feed rename restores the preserved feed and raises the original error', async (t) => {
  const directory = await mkdtemp(path.join(tmpdir(), 'ohmyc-feed-rollback-'))
  t.after(() => rm(directory, { recursive: true, force: true }))
  const previousFeed = currentFeed('0.2.1-canary.41')
  const nextFeed = currentFeed(identity.version)
  const assets = new Map([['latest.json', `${JSON.stringify(previousFeed, null, 2)}\n`]])
  const calls = []
  const publisher = new GitHubPublisher('JiangWeixian/ohmyc', directory)
  publisher.viewRelease = async () => ({ databaseId: 1 })
  publisher.releaseAssets = async () => [
    { id: 1, name: 'latest.json' },
    { id: 2, name: 'latest.next.json' },
  ]
  publisher.downloadAsset = async (_tag, name, destination) => {
    await mkdir(destination, { recursive: true })
    const file = path.join(destination, name)
    await writeFile(file, assets.get(name))
    return file
  }
  publisher.gh = async (args) => {
    calls.push(args)
    if (args[0] === 'release' && args[1] === 'upload') {
      const [file, name] = args[3].split('#')
      assets.set(name, await readFile(file, 'utf8'))
    }
    if (args[0] === 'api' && args[2] === 'DELETE') {
      assets.delete('latest.json')
    }
    if (args[0] === 'api' && args[2] === 'PATCH') {
      throw new Error('injected PATCH failure')
    }
    return ''
  }

  await assert.rejects(
    publisher.replaceFeed('canary', nextFeed, { feed: previousFeed, recoverStaged: false }),
    /injected PATCH failure/,
  )
  assert.equal(assets.get('latest.json'), `${JSON.stringify(previousFeed, null, 2)}\n`)
  const backupIndex = calls.findIndex(args => args[3]?.endsWith('#latest.backup.json'))
  const deleteIndex = calls.findIndex(args => args[2] === 'DELETE')
  const patchIndex = calls.findIndex(args => args[2] === 'PATCH')
  assert.ok(backupIndex !== -1 && backupIndex < deleteIndex)
  assert.ok(calls.slice(patchIndex).some(args => args[3]?.endsWith('#latest.json')))
})
