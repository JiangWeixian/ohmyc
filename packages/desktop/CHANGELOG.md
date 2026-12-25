# @ohmyc/desktop

## 0.2.0

### Minor Changes

- 6c2d660: Add Agent tabs to the Skills page and replace the full library with Active, Fading, Dormant, and Never used activity tiers driven by recorded sessions. Include unmatched recorded skills, plugin-name merging, source labels, tier tooltips, and stable sparkline interactions across browser engines.
- 6c2d660: Add opt-in Antigravity quota monitoring through the official `agy` JSON usage report. Show Gemini and Claude+GPT five-hour and weekly windows with reset times, while coalescing refreshes for 15 minutes and avoiding OAuth tokens, internal APIs, automatic updates, and browser sign-in prompts.
- 97d94b8: Add CC Host quota support for Claude Code. When the active Anthropic endpoint is cchost.ai, OhMyC uses CC Host's documented `/v1/usage` API to show Claude quota windows and reset times while preserving the existing OAuth fallback for official Claude accounts.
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
- 6c2d660: Add Top 3 skill usage cards with Ghost ranks and weekly trends, plus directly routable skill details with recorded uses and estimated content tokens.
- a12e63f: Show current calendar-week usage in the macOS menu bar and format token totals consistently without counting Codex cache twice. Add timestamped usage records for activity charts, with historical backfill and a reversible session-based statistics mode that preserves existing data.
- 0b4c4da: Add a project-level visual runtime debugging skill that guides runtime-matched reproduction, rendering-layer diagnosis, and honest visual verification. Remove the legacy `docs/superpowers` plans and specifications.

### Patch Changes

- 7e4ae14: Fix a macOS crash when closing the assistant panel and show physical key presses while composing Chinese text. Add a shortcut to open Input Monitoring settings when Global needs permission.
- 8acfb36: Keep resolved approvals and keyboard display settings current when updates arrive out of order. Close connections during panel shutdown and clear Global key display consent when the panel or keyboard display is disabled.

  Assistant snapshots now include a numeric revision for ordering reads and notifications.

- efd97e1: Count Sessions independently by creation time and show Tokens by usage-event time, preserving historical totals for sessions without events. Remove the statistics-mode switch, keep chart tooltips event-based, and calculate Timeline header totals across the full selected year and project with automatic refresh.
- 9a136db: Use Tauri's camelCase `locatorId` argument for detail queries, so duplicate component names open the selected entity rather than the first match.
- 2ecf07a: Fix the menu bar layout gallery jumping back to a previous preview when pressing the arrow keys in quick succession.
- f74a577: Replace the desktop app icon with the paper-clay computer logo across macOS, Windows, and PNG bundle assets.
- 7c199d5: Split core credential, timeline, and plugin modules along their existing seams without changing runtime behavior or the crate's public API.
- f42cfc6: Generate IPC wire types from Rust and type command calls with `CommandMap`. Remove the zod schemas, so consumers of `@ohmyc/shared` must use the generated types instead.
- bb9e108: Fix OpenCode Go quota refreshes on OpenCode v2 by using the active SQLite credential and workspace, while preserving v1 authentication support.
- 96b4717: Show the latest timeline sync time in the CLI and desktop app, including for databases created by earlier versions. Reinstalling the plugin now recognizes a completed backfill.

  Prevent a macOS crash when closing the assistant panel after its web content has loaded.

- Updated dependencies [7e4ae14]
- Updated dependencies [8acfb36]
- Updated dependencies [033e6da]
- Updated dependencies [0e360e4]
- Updated dependencies [efd97e1]
- Updated dependencies [9a136db]
- Updated dependencies [2ecf07a]
- Updated dependencies [bb9e108]
- Updated dependencies [f9f8aae]
- Updated dependencies [f42cfc6]
- Updated dependencies [bb9e108]
- Updated dependencies [e01ec9c]
- Updated dependencies [bb9e108]
- Updated dependencies [5c5edd7]
- Updated dependencies [94a80a8]
- Updated dependencies [a12e63f]
  - @ohmyc/ui@0.2.0
