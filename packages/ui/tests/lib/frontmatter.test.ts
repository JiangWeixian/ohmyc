import { describe, expect, it } from 'vitest'

import { frontmatterRecord, frontmatterText, readProvenance, readRenderBadges } from '@/lib/frontmatter'

describe('frontmatter boundary readers', () => {
  it('reads string fields and returns an empty record for non-objects', () => {
    expect(frontmatterText({ name: 'reviewer' }, 'name')).toBe('reviewer')
    expect(frontmatterText({ name: 7 }, 'name')).toBeUndefined()
    expect(frontmatterRecord(null)).toEqual({})
    expect(frontmatterRecord([])).toEqual({})
  })

  it('accepts valid badges and ignores invalid values', () => {
    expect(readRenderBadges(undefined)).toEqual([])
    expect(readRenderBadges([
      { kind: 'mono', label: 'local' },
      { kind: 'pill', label: 'plugin', tone: 'warn' },
      { kind: 'pill', label: 'invalid', tone: 'other' },
      null,
      'mono',
    ])).toEqual([
      { kind: 'mono', label: 'local' },
      { kind: 'pill', label: 'plugin', tone: 'warn' },
      { kind: 'pill', label: 'invalid' },
    ])
  })

  it('reads provenance only when both wire fields are strings', () => {
    expect(readProvenance({ provenance: { importPath: '/tmp/a', importedAt: '2026-01-01' } })).toEqual({
      importPath: '/tmp/a',
      importedAt: '2026-01-01',
    })
    expect(readProvenance({ provenance: null })).toBeUndefined()
    expect(readProvenance({ provenance: { importPath: '/tmp/a' } })).toBeUndefined()
    expect(readProvenance({})).toBeUndefined()
  })
})
