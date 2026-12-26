import {
  existsSync,
  mkdtempSync,
  rmSync,
} from 'node:fs'
import os from 'node:os'
import path from 'node:path'

import {
  afterEach,
  describe,
  expect,
  it,
} from 'vitest'

import { copyTimelinePluginAssets, resolveTimelinePluginPackageDir } from '../tsup.config'

describe('CLI timeline plugin build assets', () => {
  let tmpDir: string | undefined

  afterEach(() => {
    if (tmpDir) {
      rmSync(tmpDir, { recursive: true, force: true })
    }
  })

  it('copies package plugin manifests and runtime files into dist', () => {
    tmpDir = mkdtempSync(path.join(os.tmpdir(), 'ohmyc-cli-assets-'))
    const outputDir = path.join(tmpDir, 'plugins', 'timeline')

    copyTimelinePluginAssets({ outputDir })

    for (const asset of [
      '.antigravity-plugin/plugin.json',
      '.claude-plugin/plugin.json',
      '.codex-plugin/plugin.json',
      'assets/icon.png',
      'hooks.json',
      'hooks/claude/hooks.json',
      'hooks/hooks.json',
      'dist/claude/assistant.mjs',
      'dist/codex/assistant.mjs',
      'dist/ingest.mjs',
      'package.json',
    ]) {
      expect(existsSync(path.join(outputDir, asset)), asset).toBe(true)
    }
    expect(existsSync(path.join(outputDir, '.agents/skills'))).toBe(false)
  })

  it('does not copy the removed monorepo plugin source tree', () => {
    expect(resolveTimelinePluginPackageDir()).toContain(`${path.sep}node_modules${path.sep}@ohmyc${path.sep}timeline-plugin`)
  })
})
