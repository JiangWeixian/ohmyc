import { execFile } from 'node:child_process'
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import {
  appendFile,
  copyFile,
  mkdir,
  readdir,
  readFile,
  stat,
  writeFile,
} from 'node:fs/promises'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { isDeepStrictEqual, promisify } from 'node:util'

const execFileAsync = promisify(execFile)
const FEED_TAGS = { stable: 'updater-stable', canary: 'updater-canary' }
const VERSION_PATTERN = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-canary\.(0|[1-9]\d*))?$/

export function parseReleaseVersion(value) {
  const match = VERSION_PATTERN.exec(value)
  if (!match) {
    throw new Error(`Unsupported release version: ${value}`)
  }
  const parts = match.slice(1, 4).map(Number)
  if (parts.some(part => !Number.isSafeInteger(part))) {
    throw new Error(`Release version is too large: ${value}`)
  }
  const canary = match[4] === undefined ? null : Number(match[4])
  if (canary !== null && !Number.isSafeInteger(canary)) {
    throw new Error(`Canary run number is too large: ${value}`)
  }
  return {
    major: parts[0],
    minor: parts[1],
    patch: parts[2],
    canary,
    channel: canary === null ? 'stable' : 'canary',
  }
}

export function compareReleaseVersions(left, right) {
  const a = typeof left === 'string' ? parseReleaseVersion(left) : left
  const b = typeof right === 'string' ? parseReleaseVersion(right) : right
  for (const key of ['major', 'minor', 'patch']) {
    if (a[key] !== b[key]) {
      return a[key] < b[key] ? -1 : 1
    }
  }
  if (a.canary === b.canary) {
    return 0
  }
  if (a.canary === null) {
    return 1
  }
  if (b.canary === null) {
    return -1
  }
  return a.canary < b.canary ? -1 : 1
}

function branchSlug(branch) {
  const slug = branch
    .toLowerCase()
    .replaceAll(/[^a-z0-9]+/g, '-')
    .replaceAll(/^-+|-+$/g, '')
    .slice(0, 40)
    .replaceAll(/-+$/g, '')
  if (!slug) {
    throw new Error(`Could not derive a draft slot from branch: ${branch}`)
  }
  return slug
}

export function resolveIdentity({
  mode,
  inputTag = '',
  branch = '',
  runNumber,
  baseVersion = '0.1.0',
  formalTags = [],
  ref = '',
  mainContains = false,
}) {
  if (mode === 'draft') {
    const slug = branchSlug(branch)
    const version = `0.0.0-draft-${slug}`
    return {
      mode,
      channel: 'draft',
      version,
      tag: `v${version}`,
      ref,
      prerelease: true,
      releaseName: `OhMyC draft (${branch})`,
    }
  }

  if (mode === 'canary') {
    const run = Number(runNumber)
    if (!Number.isSafeInteger(run) || run < 1 || String(run) !== String(runNumber)) {
      throw new Error(`Invalid workflow run number: ${runNumber}`)
    }
    const stableTags = formalTags
      .filter(tag => /^v(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/.test(tag))
      .map(tag => tag.slice(1))
      .toSorted(compareReleaseVersions)
    const base = stableTags.at(-1) ?? baseVersion
    const parsed = parseReleaseVersion(base)
    if (parsed.channel !== 'stable') {
      throw new Error(`Canary base must be stable: ${base}`)
    }
    const core = stableTags.length > 0
      ? `${parsed.major}.${parsed.minor}.${parsed.patch + 1}`
      : `${parsed.major}.${parsed.minor}.${parsed.patch}`
    const version = `${core}-canary.${run}`
    return {
      mode,
      channel: 'canary',
      version,
      tag: `v${version}`,
      ref,
      prerelease: true,
      releaseName: `OhMyC v${version}`,
    }
  }

  if (mode === 'stable') {
    if (!/^v(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/.test(inputTag)) {
      throw new Error(`Stable releases require an exact vX.Y.Z tag: ${inputTag}`)
    }
    if (!mainContains) {
      throw new Error(`Stable tag must be contained in origin/main: ${inputTag}`)
    }
    const version = inputTag.slice(1)
    return {
      mode,
      channel: 'stable',
      version,
      tag: inputTag,
      ref,
      prerelease: false,
      releaseName: `OhMyC ${inputTag}`,
    }
  }
  throw new Error(`Unknown release mode: ${mode}`)
}

export function applyBundleVersion(config, identity, runnerOs) {
  const windows = runnerOs === 'Windows'
  config.version = identity.mode === 'draft' && windows ? '0.0.0-1' : identity.version
  config.bundle.createUpdaterArtifacts = identity.mode !== 'draft'
  if (identity.mode === 'canary' && windows) {
    const { major, minor, patch, canary } = parseReleaseVersion(identity.version)
    config.bundle.windows ??= {}
    config.bundle.windows.wix ??= {}
    config.bundle.windows.wix.version = `${major}.${minor}.${patch}.${canary}`
  }
  return config
}

function windowsMsiSourceVersion(identity) {
  const config = applyBundleVersion({ bundle: {} }, identity, 'Windows')
  return config.bundle.windows?.wix?.version ?? config.version
}

async function walkFiles(directory) {
  const entries = await readdir(directory, { withFileTypes: true })
  const files = []
  for (const entry of entries) {
    if (entry.name === '.canonical') {
      continue
    }
    const absolute = path.join(directory, entry.name)
    if (entry.isDirectory()) {
      files.push(...await walkFiles(absolute))
    } else if (entry.isFile()) {
      files.push(absolute)
    }
  }
  return files
}

async function sha256(file) {
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(file)) {
    hash.update(chunk)
  }
  return hash.digest('hex')
}

async function collectArtifacts(artifactsDir, identity) {
  const allFiles = await walkFiles(artifactsDir)
  const stageDir = path.join(artifactsDir, '.canonical')
  await mkdir(stageDir, { recursive: true })
  const windowsVersion = identity.mode === 'draft' ? '0.0.0-1' : identity.version
  const msiVersion = windowsMsiSourceVersion(identity)

  async function select(label, suffix, expectedVersion, canonicalName) {
    const matches = allFiles.filter(file => path.basename(file).endsWith(suffix))
    if (matches.length !== 1) {
      throw new Error(`${label} must have exactly one artifact, found ${matches.length}`)
    }
    const source = matches[0]
    if (!path.basename(source).includes(`_${expectedVersion}_`)) {
      throw new Error(`${label} has cross-release metadata: ${path.basename(source)}`)
    }
    const sourceStat = await stat(source)
    if (sourceStat.size === 0) {
      throw new Error(`${label} is empty`)
    }
    const destination = path.join(stageDir, canonicalName)
    await copyFile(source, destination)
    return { path: destination, name: canonicalName }
  }

  const manualFiles = {
    macDmg: await select('macOS DMG', '.dmg', identity.version, `OhMyC_${identity.version}_aarch64.dmg`),
    windowsInstaller: await select('Windows NSIS installer', '-setup.exe', windowsVersion, `OhMyC_${identity.version}_x64-setup.exe`),
    windowsMsi: await select('Windows MSI', '.msi', msiVersion, `OhMyC_${identity.version}_x64_en-US.msi`),
  }
  if (identity.mode === 'draft') {
    return manualFiles
  }

  return {
    ...manualFiles,
    macUpdate: await select('macOS updater package', '.app.tar.gz', identity.version, `OhMyC_${identity.version}_aarch64.app.tar.gz`),
    macSignature: await select('macOS updater signature', '.app.tar.gz.sig', identity.version, `OhMyC_${identity.version}_aarch64.app.tar.gz.sig`),
    windowsSignature: await select('Windows updater signature', '-setup.exe.sig', windowsVersion, `OhMyC_${identity.version}_x64-setup.exe.sig`),
  }
}

export { collectArtifacts }

function assertSignatureVersion(signature, version, label) {
  const encoded = signature.trim()
  const envelope = Buffer.from(encoded, 'base64').toString('utf8')
  if (!encoded || Buffer.from(envelope, 'utf8').toString('base64') !== encoded) {
    throw new Error(`${label} updater signature is not valid Base64`)
  }
  const signedVersion = `version:${version}`
  const valid = envelope
    .split(/\r?\n/)
    .some(line => line.startsWith('trusted comment:') && line.endsWith(signedVersion))
  if (!valid) {
    throw new Error(`${label} updater signature does not embed exact candidate version ${version}`)
  }
}

async function validateCandidateSignatures(files, identity) {
  const signatures = await Promise.all([
    readFile(files.macSignature.path, 'utf8'),
    readFile(files.windowsSignature.path, 'utf8'),
  ])
  assertSignatureVersion(signatures[0], identity.version, 'macOS')
  assertSignatureVersion(signatures[1], identity.version, 'Windows')
}

function assertRfc3339(value) {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$/.test(value)
    || Number.isNaN(Date.parse(value))) {
    throw new Error(`Invalid RFC 3339 publication date: ${value}`)
  }
}

export async function buildManifest({ identity, files, notes, publishedAt, repository }) {
  if (!notes?.trim()) {
    throw new Error('Release notes are required')
  }
  assertRfc3339(publishedAt)
  if (parseReleaseVersion(identity.version).channel !== identity.channel) {
    throw new Error(`Cross-channel candidate: ${identity.channel} ${identity.version}`)
  }
  const releaseBase = `https://github.com/${repository}/releases/download/${identity.tag}`
  const macSignatureContents = await readFile(files.macSignature.path, 'utf8')
  const windowsSignatureContents = await readFile(files.windowsSignature.path, 'utf8')
  const macSignature = macSignatureContents.trim()
  const windowsSignature = windowsSignatureContents.trim()
  if (!macSignature || !windowsSignature) {
    throw new Error('Updater signatures cannot be empty')
  }
  assertSignatureVersion(macSignature, identity.version, 'macOS')
  assertSignatureVersion(windowsSignature, identity.version, 'Windows')

  const manifest = {
    version: identity.version,
    notes,
    pub_date: publishedAt,
    platforms: {
      'darwin-aarch64': {
        signature: macSignature,
        url: `${releaseBase}/${files.macUpdate.name}`,
      },
      'windows-x86_64': {
        signature: windowsSignature,
        url: `${releaseBase}/${files.windowsInstaller.name}`,
      },
    },
  }
  for (const platform of Object.values(manifest.platforms)) {
    if (!platform.url.includes(`/download/${identity.tag}/`)) {
      throw new Error('Updater URL must use the immutable version tag')
    }
  }
  return manifest
}

function validateExistingFeed(feed, channel) {
  if (!feed || typeof feed !== 'object') {
    throw new Error('The current feed is not a JSON object')
  }
  const parsed = parseReleaseVersion(feed.version)
  if (parsed.channel !== channel) {
    throw new Error(`Cross-channel feed: ${feed.version}`)
  }
  if (!feed.notes?.trim()) {
    throw new Error('The current feed has no notes')
  }
  assertRfc3339(feed.pub_date)
  for (const key of ['darwin-aarch64', 'windows-x86_64']) {
    if (!feed.platforms?.[key]?.signature?.trim() || !feed.platforms?.[key]?.url) {
      throw new Error(`The current feed is incomplete for ${key}`)
    }
  }
}

export function assertFeedCandidate(identity, currentFeed) {
  if (currentFeed === null) {
    return
  }
  validateExistingFeed(currentFeed, identity.channel)
  if (compareReleaseVersions(identity.version, currentFeed.version) < 0) {
    throw new Error(`Refusing to replace newer ${identity.channel} feed ${currentFeed.version} with ${identity.version}`)
  }
}

export async function publishCandidate({ identity, artifactsDir, repository, io }) {
  const files = await collectArtifacts(artifactsDir, identity)
  await validateCandidateSignatures(files, identity)
  const feedState = await io.readCurrentFeed(identity.channel)
  assertFeedCandidate(identity, feedState.feed)

  await io.ensureRelease(identity)
  await io.uploadVersionedAssets(identity, files)
  const release = await io.publishRelease(identity)
  const manifest = await buildManifest({
    identity,
    files,
    notes: release.body,
    publishedAt: release.publishedAt,
    repository,
  })
  await io.verifyVersionedAssets(manifest)
  await io.replaceFeed(identity.channel, manifest, feedState)
  return manifest
}

export class GitHubPublisher {
  constructor(repository, workDir) {
    this.repository = repository
    this.workDir = workDir
  }

  async gh(args) {
    const { stdout } = await execFileAsync('gh', args, {
      env: process.env,
      maxBuffer: 16 * 1024 * 1024,
    })
    return stdout.trim()
  }

  async viewRelease(tag) {
    try {
      const raw = await this.gh([
        'release', 'view', tag,
        '--repo', this.repository,
        '--json', 'body,databaseId,isDraft,publishedAt,tagName',
      ])
      return JSON.parse(raw)
    } catch (error) {
      if (/release not found|not found/i.test(error.stderr ?? error.message)) {
        return null
      }
      throw error
    }
  }

  async ensureRelease(identity) {
    const existing = await this.viewRelease(identity.tag)
    if (existing) {
      return existing
    }
    const args = [
      'release', 'create', identity.tag,
      '--repo', this.repository,
      '--target', identity.ref,
      '--title', identity.releaseName,
      '--draft',
      '--generate-notes',
    ]
    if (identity.prerelease) {
      args.push('--prerelease')
    }
    await this.gh(args)
    const created = await this.viewRelease(identity.tag)
    if (!created) {
      throw new Error(`Could not read created release ${identity.tag}`)
    }
    return created
  }

  async releaseAssets(releaseId) {
    const raw = await this.gh(['api', `repos/${this.repository}/releases/${releaseId}/assets`, '--paginate'])
    return JSON.parse(raw)
  }

  async downloadAsset(tag, name, directory) {
    await mkdir(directory, { recursive: true })
    await this.gh([
      'release', 'download', tag,
      '--repo', this.repository,
      '--pattern', name,
      '--dir', directory,
      '--clobber',
    ])
    return path.join(directory, name)
  }

  async uploadVersionedAssets(identity, files) {
    const release = await this.viewRelease(identity.tag)
    if (!release) {
      throw new Error(`Versioned release is missing: ${identity.tag}`)
    }
    const assets = await this.releaseAssets(release.databaseId)
    for (const file of Object.values(files)) {
      const existing = assets.find(asset => asset.name === file.name)
      if (existing) {
        const localDigest = await sha256(file.path)
        let remoteDigest = existing.digest?.replace(/^sha256:/, '')
        if (!remoteDigest) {
          const directory = path.join(this.workDir, 'verify-existing')
          const downloaded = await this.downloadAsset(identity.tag, file.name, directory)
          remoteDigest = await sha256(downloaded)
        }
        if (remoteDigest !== localDigest) {
          throw new Error(`Published asset differs from the candidate: ${file.name}`)
        }
        continue
      }
      await this.gh(['release', 'upload', identity.tag, `${file.path}#${file.name}`, '--repo', this.repository])
    }
  }

  async publishRelease(identity) {
    const args = ['release', 'edit', identity.tag, '--repo', this.repository, '--draft=false', identity.prerelease ? '--prerelease' : '--prerelease=false']
    await this.gh(args)
    const release = await this.viewRelease(identity.tag)
    if (!release || release.isDraft || !release.publishedAt) {
      throw new Error(`Versioned release did not become public: ${identity.tag}`)
    }
    return release
  }

  async verifyVersionedAssets(manifest) {
    for (const platform of Object.values(manifest.platforms)) {
      const response = await fetch(platform.url, { redirect: 'follow' })
      if (!response.ok) {
        throw new Error(`Updater asset URL returned ${response.status}: ${platform.url}`)
      }
      await response.body?.cancel()
    }
  }

  async readCurrentFeed(channel) {
    const tag = FEED_TAGS[channel]
    const response = await fetch(`https://github.com/${this.repository}/releases/download/${tag}/latest.json`)
    if (response.ok) {
      return { feed: await response.json(), recoverStaged: false }
    }
    if (response.status !== 404) {
      throw new Error(`Current ${channel} feed returned ${response.status}`)
    }

    const release = await this.viewRelease(tag)
    if (!release) {
      throw new Error(`Bootstrap the fixed ${tag} release before publishing`)
    }
    const assets = await this.releaseAssets(release.databaseId)
    if (assets.length === 0) {
      return { feed: null, recoverStaged: false }
    }

    const next = assets.find(asset => asset.name === 'latest.next.json')
    const recoveryAssetsOnly = assets.every(asset => ['latest.next.json', 'latest.backup.json'].includes(asset.name))
    if (!next || !recoveryAssetsOnly) {
      throw new Error(`The established ${channel} feed is missing latest.json`)
    }

    const stagedDownload = await this.downloadAsset(tag, 'latest.next.json', path.join(this.workDir, 'recover-staged'))
    const staged = JSON.parse(await readFile(stagedDownload, 'utf8'))
    return { feed: staged, recoverStaged: true }
  }

  async replaceFeed(channel, manifest, feedState) {
    const { feed: currentFeed, recoverStaged } = feedState
    if (!recoverStaged && currentFeed !== null && isDeepStrictEqual(currentFeed, manifest)) {
      return
    }
    const tag = FEED_TAGS[channel]
    const release = await this.viewRelease(tag)
    if (!release) {
      throw new Error(`Bootstrap the fixed ${tag} release before publishing`)
    }
    const contents = `${JSON.stringify(manifest, null, 2)}\n`
    const staged = path.join(this.workDir, 'latest.next.json')
    await writeFile(staged, contents)
    await this.gh(['release', 'upload', tag, `${staged}#latest.next.json`, '--repo', this.repository, '--clobber'])

    const stagedDownload = await this.downloadAsset(tag, 'latest.next.json', path.join(this.workDir, 'verify-staged'))
    if (await readFile(stagedDownload, 'utf8') !== contents) {
      throw new Error('Staged feed verification failed')
    }
    const assets = await this.releaseAssets(release.databaseId)
    const latest = assets.find(asset => asset.name === 'latest.json')
    const next = assets.find(asset => asset.name === 'latest.next.json')
    if (!next) {
      throw new Error('Staged feed asset is missing after upload')
    }

    const backup = path.join(this.workDir, 'latest.backup.json')
    if (latest) {
      if (currentFeed === null) {
        throw new Error(`The established ${channel} feed could not be preserved`)
      }
      await writeFile(backup, `${JSON.stringify(currentFeed, null, 2)}\n`)
      await this.gh(['release', 'upload', tag, `${backup}#latest.backup.json`, '--repo', this.repository, '--clobber'])
      await this.gh(['api', '-X', 'DELETE', `repos/${this.repository}/releases/assets/${latest.id}`])
    }

    try {
      await this.gh(['api', '-X', 'PATCH', `repos/${this.repository}/releases/assets/${next.id}`, '-f', 'name=latest.json'])
    } catch (error) {
      if (latest) {
        try {
          await this.gh(['release', 'upload', tag, `${backup}#latest.json`, '--repo', this.repository, '--clobber'])
        } catch (restoreError) {
          throw new AggregateError([error, restoreError], `Failed to replace and restore the ${channel} feed`)
        }
      }
      throw error
    }

    const finalDownload = await this.downloadAsset(tag, 'latest.json', path.join(this.workDir, 'verify-feed'))
    if (await readFile(finalDownload, 'utf8') !== contents) {
      throw new Error('Published feed verification failed')
    }
  }
}

async function publishDraft(identity, artifactsDir, repository) {
  const files = await collectArtifacts(artifactsDir, identity)
  const publisher = new GitHubPublisher(repository, artifactsDir)
  let release = await publisher.viewRelease(identity.tag)
  if (!release) {
    const args = [
      'release', 'create', identity.tag,
      '--repo', repository,
      '--target', identity.ref,
      '--title', identity.releaseName,
      '--draft',
      '--prerelease',
      '--generate-notes',
    ]
    await publisher.gh(args)
    release = await publisher.viewRelease(identity.tag)
  }
  if (!release) {
    throw new Error(`Could not create draft release ${identity.tag}`)
  }
  await publisher.gh([
    'release', 'upload', identity.tag,
    ...Object.values(files).map(file => `${file.path}#${file.name}`),
    '--repo', repository,
    '--clobber',
  ])
  await publisher.gh(['release', 'edit', identity.tag, '--repo', repository, '--draft=true', '--prerelease'])
}

function modeFromEnvironment(env) {
  if (env.GITHUB_EVENT_NAME === 'workflow_dispatch') {
    return env.RELEASE_KIND === 'official' ? 'stable' : 'draft'
  }
  if (env.GITHUB_EVENT_NAME === 'push' && env.GITHUB_REF?.startsWith('refs/tags/')) {
    return 'stable'
  }
  if (env.GITHUB_EVENT_NAME === 'push' && env.GITHUB_REF === 'refs/heads/develop') {
    return 'canary'
  }
  throw new Error(`Unsupported release trigger: ${env.GITHUB_EVENT_NAME} ${env.GITHUB_REF}`)
}

async function git(args) {
  const { stdout } = await execFileAsync('git', args)
  return stdout.trim()
}

async function identityFromCheckout(env) {
  const mode = modeFromEnvironment(env)
  const inputTag = mode === 'stable'
    ? (env.GITHUB_EVENT_NAME === 'push' ? env.GITHUB_REF_NAME : env.INPUT_TAG)
    : ''
  const ref = mode === 'stable'
    ? await git(['rev-parse', `${inputTag}^{commit}`])
    : await git(['rev-parse', 'HEAD'])
  let mainContains = false
  if (mode === 'stable') {
    await execFileAsync('git', ['merge-base', '--is-ancestor', ref, 'origin/main'])
    mainContains = true
  }
  const tagList = mode === 'canary' ? await git(['tag', '--list', 'v*']) : ''
  const formalTags = tagList.split('\n').filter(Boolean)
  const config = JSON.parse(await readFile('packages/desktop/src-tauri/tauri.conf.json', 'utf8'))
  return resolveIdentity({
    mode,
    inputTag,
    branch: env.GITHUB_REF_NAME,
    runNumber: env.GITHUB_RUN_NUMBER,
    baseVersion: config.version,
    formalTags,
    ref,
    mainContains,
  })
}

function identityFromOutputs(env) {
  return {
    mode: env.RELEASE_MODE,
    channel: env.RELEASE_CHANNEL,
    version: env.RELEASE_VERSION,
    tag: env.RELEASE_TAG,
    ref: env.RELEASE_REF,
    prerelease: env.RELEASE_PRERELEASE === 'true',
    releaseName: env.RELEASE_NAME,
  }
}

async function main() {
  const command = process.argv[2]
  if (command === 'identity') {
    const identity = await identityFromCheckout(process.env)
    if (process.env.GITHUB_OUTPUT) {
      await appendFile(process.env.GITHUB_OUTPUT, [
        `mode=${identity.mode}`,
        `channel=${identity.channel}`,
        `version=${identity.version}`,
        `tag=${identity.tag}`,
        `ref=${identity.ref}`,
        `prerelease=${identity.prerelease}`,
        `release_name=${identity.releaseName}`,
        '',
      ].join('\n'))
    }
    console.log(JSON.stringify(identity, null, 2))
    return
  }
  if (command === 'publish') {
    const identity = identityFromOutputs(process.env)
    const repository = process.env.GITHUB_REPOSITORY
    const artifactsDir = process.env.ARTIFACTS_DIR ?? 'artifacts'
    if (!repository) {
      throw new Error('GITHUB_REPOSITORY is required')
    }
    await (identity.mode === 'draft'
      ? publishDraft(identity, artifactsDir, repository)
      : publishCandidate({
          identity,
          artifactsDir,
          repository,
          io: new GitHubPublisher(repository, artifactsDir),
        }))
    return
  }
  throw new Error('Usage: desktop-update-release.mjs identity|publish')
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await main()
  } catch (error) {
    console.error(error.message)
    process.exitCode = 1
  }
}
