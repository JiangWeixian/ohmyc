# @ohmyc/shared

## 1.0.0

### Major Changes

- f42cfc6: Generate IPC wire types from Rust and type command calls with `CommandMap`. Remove the zod schemas, so consumers of `@ohmyc/shared` must use the generated types instead.

### Minor Changes

- 7e4ae14: Fix a macOS crash when closing the assistant panel and show physical key presses while composing Chinese text. Add a shortcut to open Input Monitoring settings when Global needs permission.
- 8acfb36: Keep resolved approvals and keyboard display settings current when updates arrive out of order. Close connections during panel shutdown and clear Global key display consent when the panel or keyboard display is disabled.

  Assistant snapshots now include a numeric revision for ordering reads and notifications.

- a6c722c: Add typed desktop update commands and snapshots for stable and canary release channels.
- f9f8aae: Add an optional Global key display for Mini on macOS. With Input Monitoring permission, Mini shows the current physical key and modifiers from other apps. Keep T3 Code visible in the assistant rail while its local database is connected, including between active threads.
- ddb8ab2: Expose provider locator metadata on shared agent, command, skill, and plugin schemas so clients can distinguish Codex, Claude, OpenCode, and shared resource origins.
- 5c5edd7: Explorer gains an opencode provider, per-source filtering, and origin-aware entity cards.

  - Shared: `Agent`/`Skill`/`Command` schemas carry optional `origins` and `badges` fields; new `OriginEnum` and `RenderBadgeSchema` Zod exports.
  - CLI: `/api/{agents,skills,commands}` and their detail routes flow through the provider registry; responses include provider-supplied `badges` and `origins`. Detail handlers resolve entities via the registry for any source (origin, project, local), fixing 404s on `source=opencode` and `source=project`.
  - UI: new Explorer-only `<SourceSwitcher>` header dropdown (last-on guard, persisted to `localStorage` as `ohmyc.sources`); `useAgents`/`useSkills`/`useCommands` thread the selection through a sorted `?origins=` query and cache key. `EntityCard` renders an origin chip plus provider-driven badges instead of per-type schema branching. Detail panel surfaces opencode `mode` and flattens one-level frontmatter objects (e.g. `permission.edit`).

### Patch Changes

- d361ce2: Add proper `dist`-based entry points and `exports` to `@ohmyc/shared`.
- 9a136db: Use Tauri's camelCase `locatorId` argument for detail queries, so duplicate component names open the selected entity rather than the first match.
