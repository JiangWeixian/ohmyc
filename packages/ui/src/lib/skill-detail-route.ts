export interface SkillRouteIdentity {
  id: string
  locatorId?: string
}

export function skillDetailPath(identity: SkillRouteIdentity): string {
  const path = `/explore/skills/${encodeURIComponent(identity.id)}`
  return identity.locatorId
    ? `${path}?locatorId=${encodeURIComponent(identity.locatorId)}`
    : path
}
