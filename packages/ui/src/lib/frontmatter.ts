import type { JsonValue, RenderBadge, StoreComponentProvenance } from '@ohmyc/shared'

type JsonObject = { [key: string]: JsonValue }

function asObject(value: JsonValue): JsonObject | null {
  return value !== null && typeof value === 'object' && !Array.isArray(value) ? value : null
}

export function frontmatterRecord(value: JsonValue): JsonObject {
  return asObject(value) ?? {}
}

export function frontmatterText(value: JsonValue, key: string): string | undefined {
  const field = frontmatterRecord(value)[key]
  return typeof field === 'string' ? field : undefined
}

export function readRenderBadges(values: JsonValue[] | undefined): RenderBadge[] {
  return (values ?? []).flatMap((value) => {
    const object = asObject(value)
    if (!object || (object.kind !== 'mono' && object.kind !== 'pill') || typeof object.label !== 'string') {
      return []
    }
    const badge: RenderBadge = { kind: object.kind, label: object.label }
    return object.tone === 'neutral' || object.tone === 'warn' ? [{ ...badge, tone: object.tone }] : [badge]
  })
}

export function readProvenance(entity: object): StoreComponentProvenance | undefined {
  if (!('provenance' in entity)) {
    return undefined
  }
  const value = (entity as { provenance?: unknown }).provenance
  if (value === null || typeof value !== 'object' || Array.isArray(value)) {
    return undefined
  }
  const { importPath, importedAt } = value as Record<string, unknown>
  return typeof importPath === 'string' && typeof importedAt === 'string' ? { importPath, importedAt } : undefined
}
