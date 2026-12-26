# @ohmyc/cli

[![CI](https://github.com/JiangWeixian/ohmyc/actions/workflows/ci.yml/badge.svg)](https://github.com/JiangWeixian/ohmyc/actions/workflows/ci.yml)

Manage the [OhMyC](https://github.com/JiangWeixian/ohmyc) Timeline plugin for Claude Code and import local transcripts into SQLite.

## Quick start

Use Node.js 22 or later with `node:sqlite` available. Install `jq` for the plugin checks.

```sh
pnpm add @ohmyc/cli
pnpm exec ohmyc dashboard --install
pnpm exec ohmyc dashboard --doctor
```

Installation registers the bundled plugin in `~/.claude/plugins/installed_plugins.json`.
After upgrading the CLI, run `ohmyc dashboard --install` again to refresh
the registered path and version from the bundled plugin.
If the database has no previous sync, the CLI imports transcripts from
`~/.claude/projects/`. Use the [desktop app](https://github.com/JiangWeixian/ohmyc/releases) to view the timeline.

## Manage the plugin

Pass one action per invocation. Run `pnpm exec ohmyc dashboard --help` for the command list.

| Option | Type | Default | Example | Description |
| --- | --- | --- | --- | --- |
| `--install` | `boolean` | Off | `ohmyc dashboard --install` | Register the plugin and run the initial import. |
| `--sync` | `boolean` | Off | `ohmyc dashboard --sync` | Scan transcripts and import missing sessions. |
| `--doctor` | `boolean` | Off | `ohmyc dashboard --doctor` | Check plugin registration, `jq` availability, and database integrity. |
| `--uninstall` | `boolean` | Off | `ohmyc dashboard --uninstall` | Remove the plugin registration and keep the database. |

## Files and logs

The CLI stores the database at `~/.config/ohmyc/timeline.db` and rotates logs
daily under `~/.config/ohmyc/logs/`. Check `current.log` for the latest output.
Set `OHMYC_HOME` to change the data directory or `AGENT_HOME` to change the
Claude Code directory.

## Development

Run from the repository root.

```sh
pnpm install
pnpm --filter @ohmyc/cli... build
pnpm --filter @ohmyc/cli test
node packages/cli/dist/index.mjs dashboard --help
```

---

Built with care ฅ(=｀ω´=)ฅ
