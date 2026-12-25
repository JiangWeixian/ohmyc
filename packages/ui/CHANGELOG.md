# @ohmyc/ui

## 0.2.0

### Minor Changes

- bb9e108: Add a real-data menu bar layout gallery with Trend, Bricks, and Quota Focus presets. Persist the selected Popover layout, synchronize it across windows, and remove the temporary chart switch. Add accessible carousel controls and reduced-motion-safe pointer previews.
- f9f8aae: Add an optional Global key display for Mini on macOS. With Input Monitoring permission, Mini shows the current physical key and modifiers from other apps. Keep T3 Code visible in the assistant rail while its local database is connected, including between active threads.
- bb9e108: Add subscription quota monitoring: a new Quota page (`/explore/quota`) and a
  menubar popover section that show remaining usage and reset times for Claude,
  Codex, Cursor, Grok, Gemini, Kimi, OpenCode Go, and GLM Coding Plan.

  - Quota page renders every window a provider actually has (5h / weekly /
    monthly), heat-ladder bars with a pace tick, credit meters, and honest
    state cards for not-logged-in / expired / rate-limited providers.
  - Menubar popover lists the three most-constrained providers as two-line
    blocks with per-window bars.
  - Desktop gains `quota_list` / `quota_refresh` commands and a 5-minute
    poller thread emitting `quota:changed`; credentials are read-only and
    Claude polling is opt-in (`OHMYC_QUOTA_CLAUDE_ENABLED=1`).

- bb9e108: 新增设置页（/explore/settings）：quota 总开关与 8 个 provider 的独立轮询开关、主题选择、菜单栏图标显隐（隐藏前提示找回方式）。设置存于 `~/.config/ohmyc/settings.json`，环境变量优先并在界面标注覆盖；主题从 localStorage 自动迁移，升级不丢选择。macOS 从「应用程序」重新打开现在会回到主窗口。
- 5c5edd7: Explorer gains an opencode provider, per-source filtering, and origin-aware entity cards.

  - Shared: `Agent`/`Skill`/`Command` schemas carry optional `origins` and `badges` fields; new `OriginEnum` and `RenderBadgeSchema` Zod exports.
  - CLI: `/api/{agents,skills,commands}` and their detail routes flow through the provider registry; responses include provider-supplied `badges` and `origins`. Detail handlers resolve entities via the registry for any source (origin, project, local), fixing 404s on `source=opencode` and `source=project`.
  - UI: new Explorer-only `<SourceSwitcher>` header dropdown (last-on guard, persisted to `localStorage` as `ohmyc.sources`); `useAgents`/`useSkills`/`useCommands` thread the selection through a sorted `?origins=` query and cache key. `EntityCard` renders an origin chip plus provider-driven badges instead of per-type schema branching. Detail panel surfaces opencode `mode` and flattens one-level frontmatter objects (e.g. `permission.edit`).

- a12e63f: Show current calendar-week usage in the macOS menu bar and format token totals consistently without counting Codex cache twice. Add timestamped usage records for activity charts, with historical backfill and a reversible session-based statistics mode that preserves existing data.

### Patch Changes

- 7e4ae14: Fix a macOS crash when closing the assistant panel and show physical key presses while composing Chinese text. Add a shortcut to open Input Monitoring settings when Global needs permission.
- 8acfb36: Keep resolved approvals and keyboard display settings current when updates arrive out of order. Close connections during panel shutdown and clear Global key display consent when the panel or keyboard display is disabled.

  Assistant snapshots now include a numeric revision for ordering reads and notifications.

- 033e6da: Show brand icons for Grok, Kimi, ZCode, and Antigravity sessions in the timeline and entity views. Use the Antigravity glyph for its Quota provider.
- 0e360e4: Correct the dashboard CLI instructions and reinstall command. Clarify that timeline writes use the session ID from the parsed data. Remove unused monitor and timeline helpers and two unused UI dependencies.
- efd97e1: Count Sessions independently by creation time and show Tokens by usage-event time, preserving historical totals for sessions without events. Remove the statistics-mode switch, keep chart tooltips event-based, and calculate Timeline header totals across the full selected year and project with automatic refresh.
- 9a136db: Use Tauri's camelCase `locatorId` argument for detail queries, so duplicate component names open the selected entity rather than the first match.
- 2ecf07a: Fix the menu bar layout gallery jumping back to a previous preview when pressing the arrow keys in quick succession.
- f42cfc6: Generate IPC wire types from Rust and type command calls with `CommandMap`. Remove the zod schemas, so consumers of `@ohmyc/shared` must use the generated types instead.
- e01ec9c: Rebrand all ClaudeUI references to OhMyC across CLI output, UI components, plugin names, and docs.
- 94a80a8: Use browser-scoped localStorage access for source filters and provide stable Vitest storage in Node 26.
- Updated dependencies [7e4ae14]
- Updated dependencies [8acfb36]
- Updated dependencies [0e360e4]
- Updated dependencies [a6c722c]
- Updated dependencies [d361ce2]
- Updated dependencies [efd97e1]
- Updated dependencies [9a136db]
- Updated dependencies [f9f8aae]
- Updated dependencies [f655fa1]
- Updated dependencies [f42cfc6]
- Updated dependencies [ddb8ab2]
- Updated dependencies [e01ec9c]
- Updated dependencies [5c5edd7]
- Updated dependencies [8acfb36]
- Updated dependencies [96b4717]
- Updated dependencies [a12e63f]
  - @ohmyc/shared@1.0.0
  - @ohmyc/timeline@0.2.0
