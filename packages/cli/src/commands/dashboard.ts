// Dashboard CLI subcommands for the OhMyC timeline plugin — install, uninstall, sync, doctor.
import { execSync } from 'node:child_process'
import {
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

// eslint-disable-next-line import/no-extraneous-dependencies -- tsup bundles timeline into the CLI.
import {
  backfillAll,
  closeDatabase,
  getStatus,
  openDatabase,
} from '@ohmyc/timeline'

import { logger } from '../logger'

import type { PluginInstall } from '@ohmyc/shared'
import type { NodeSqliteDatabase } from '@ohmyc/timeline/node-sqlite'

const TIMELINE_PLUGIN_PACKAGE = '@ohmyc/timeline-plugin'
const require = createRequire(import.meta.url)

// ------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------

function getCurrentDir(): string {
  return path.dirname(fileURLToPath(import.meta.url))
}

function findPackageRoot(resolvedEntry: string): string {
  let current = path.dirname(resolvedEntry)
  while (current !== path.dirname(current)) {
    if (existsSync(path.join(current, 'package.json'))) {
      return current
    }
    current = path.dirname(current)
  }
  throw new Error(`Could not find package root for ${resolvedEntry}`)
}

/** Returns the Claude Code plugins directory (respects AGENT_HOME env var). */
export function getPluginsDir(): string {
  const base = process.env.AGENT_HOME ?? path.join(process.env.HOME ?? '~', '.claude')
  return path.join(base, 'plugins')
}

/** Path to the `installed_plugins.json` registry file. */
export function getInstalledPluginsPath(): string {
  return path.join(getPluginsDir(), 'installed_plugins.json')
}

interface PluginRegistry {
  version?: number
  plugins: Record<string, PluginInstall[]>
}

export function readInstalledPlugins(): PluginRegistry {
  const file = getInstalledPluginsPath()
  let raw: string
  try {
    raw = readFileSync(file, 'utf8')
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') {
      return { version: 1, plugins: {} }
    }
    throw error
  }

  try {
    const data = JSON.parse(raw.replace(/^\uFEFF/, ''))
    if (!data?.plugins || typeof data.plugins !== 'object' || Array.isArray(data.plugins)) {
      throw new Error('Expected a plugins object')
    }
    return data
  } catch (error) {
    throw new Error(`Invalid plugin registry at ${file}. Repair it before retrying.`, { cause: error })
  }
}

export function writeInstalledPlugins(data: PluginRegistry): void {
  mkdirSync(getPluginsDir(), { recursive: true })
  const file = getInstalledPluginsPath()
  const target = lstatSync(file, { throwIfNoEntry: false })?.isSymbolicLink() ? realpathSync(file) : file
  const mode = statSync(target, { throwIfNoEntry: false })?.mode ?? 0o600
  const dir = mkdtempSync(path.join(path.dirname(target), '.ohmyc-'))
  try {
    const staged = path.join(dir, 'registry.json')
    writeFileSync(staged, JSON.stringify(data, null, 2), { mode })
    renameSync(staged, target)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

/** Checks whether `jq` is available on PATH (used for some plugin operations). */
export function hasJq(): boolean {
  try {
    execSync('jq --version', { stdio: 'ignore' })
    return true
  } catch {
    return false
  }
}

/** Resolves the timeline plugin source directory, preferring the production bundled copy. */
export function getBundledPluginDir(): string {
  return path.join(getCurrentDir(), 'plugins', 'timeline')
}

export function getTimelinePluginPackageDir(): string {
  const entryPath = require.resolve(TIMELINE_PLUGIN_PACKAGE)
  return findPackageRoot(entryPath)
}

export function getPluginSourceDir(): string {
  const bundledPath = getBundledPluginDir()
  if (existsSync(bundledPath)) {
    return bundledPath
  }

  try {
    const packagePath = getTimelinePluginPackageDir()
    if (existsSync(packagePath)) {
      return packagePath
    }
  } catch {
    // Convert module-resolution failures into the explicit install error below.
  }

  throw new Error(`Timeline plugin package not found. Reinstall or rebuild @ohmyc/cli so ${TIMELINE_PLUGIN_PACKAGE} is available.`)
}

/** Formats a Unix timestamp into a human-readable string, or "never" when undefined/invalid. */
function formatDate(ts: number | undefined): string {
  if (ts === undefined || Number.isNaN(ts)) {
    return 'never'
  }
  return new Date(ts).toLocaleString()
}

// ------------------------------------------------------------------
// runInstall
// ------------------------------------------------------------------

/** Registers the timeline plugin and runs an initial backfill if the database is empty. */
export async function runInstall(): Promise<void> {
  const pluginSourceDir = getPluginSourceDir()
  const manifestPath = path.join(pluginSourceDir, '.claude-plugin/plugin.json')
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'))
  if (typeof manifest?.version !== 'string' || !manifest.version.trim()) {
    throw new Error(`Invalid Timeline plugin version in ${manifestPath}`)
  }

  if (!hasJq()) {
    logger.warn('jq is not installed. Some plugin operations may be limited.')
  }

  // Read / create registry
  const registry = readInstalledPlugins()

  const now = new Date().toISOString()
  const installRecord: PluginInstall = {
    version: manifest.version,
    installedAt: now,
    lastUpdated: now,
    installPath: pluginSourceDir,
    isLocal: true,
    scope: 'user',
  }

  registry.plugins['ohmyc-timeline'] = [installRecord]
  writeInstalledPlugins(registry)
  logger.info('Plugin ohmyc-timeline registered.')

  // Open database and optionally backfill
  const db = openDatabase()
  try {
    const status = getStatus(db)
    if (status.lastSyncAt === undefined) {
      logger.info('Database empty. Running initial backfill...')
      const result = backfillAll(db, {
        onProgress: (done, total) => {
          logger.info(`Backfill: ${done}/${total}`)
        },
      })
      logger.info(`Backfill complete: ${result.indexed} indexed, ${result.skipped} skipped, ${result.errors} errors`)
    } else {
      logger.info(`Database already has ${status.sessionCount} sessions (last sync: ${formatDate(status.lastSyncAt)})`)
    }
  } finally {
    closeDatabase(db)
  }

  logger.info(`Install complete. Plugin source: ${pluginSourceDir}`)
}

// ------------------------------------------------------------------
// runUninstall
// ------------------------------------------------------------------

/** Removes the timeline plugin from the registry without deleting the database. */
export async function runUninstall(): Promise<void> {
  const registry = readInstalledPlugins()
  if (registry.plugins['ohmyc-timeline']) {
    delete registry.plugins['ohmyc-timeline']
    writeInstalledPlugins(registry)
  }
  logger.info('Plugin removed. Database preserved — run `ohmyc dashboard --install` to re-register.')
}

// ------------------------------------------------------------------
// runSync
// ------------------------------------------------------------------

/** Scans all transcript files and imports new or extended sessions into the timeline database. */
export async function runSync(): Promise<void> {
  const db = openDatabase()
  try {
    logger.info('Running sync...')
    const result = backfillAll(db, {
      onProgress: (done, total) => {
        logger.info(`Sync: ${done}/${total}`)
      },
    })
    logger.info(`Sync complete: ${result.indexed} indexed, ${result.skipped} skipped, ${result.errors} errors`)
  } finally {
    closeDatabase(db)
  }
}

// ------------------------------------------------------------------
// runDoctor
// ------------------------------------------------------------------

/** Runs diagnostic checks on the plugin installation, jq availability, and database integrity. */
export async function runDoctor(): Promise<void> {
  const issues: string[] = []

  // 1. Check plugin installed
  const registry = readInstalledPlugins()
  const pluginInstalled = !!registry.plugins['ohmyc-timeline']
  if (!pluginInstalled) {
    issues.push('Plugin ohmyc-timeline is not installed.')
  }

  // 2. Check jq available
  const jqAvailable = hasJq()
  if (!jqAvailable) {
    issues.push('jq is not available on PATH.')
  }

  // 3. Check DB exists and integrity
  let db: NodeSqliteDatabase | null = null
  try {
    db = openDatabase()
    const integrityResult = db.prepare('PRAGMA integrity_check').all() as Array<{ integrity_check: string }>
    const integrityOk = integrityResult.length > 0 && integrityResult[0].integrity_check === 'ok'
    if (!integrityOk) {
      issues.push(`Database integrity check failed: ${JSON.stringify(integrityResult)}`)
    }

    const status = getStatus(db)
    logger.info(`Sessions: ${status.sessionCount}`)
    logger.info(`Last sync: ${formatDate(status.lastSyncAt)}`)
  } catch (error) {
    issues.push(`Database error: ${error instanceof Error ? error.message : String(error)}`)
  } finally {
    if (db) {
      closeDatabase(db)
    }
  }

  if (issues.length > 0) {
    const summary = issues.join('\n  - ')
    throw new Error(`Issues found:\n  - ${summary}`)
  }

  logger.info('All checks passed.')
}
