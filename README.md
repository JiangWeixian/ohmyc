<p align="center">
  <a href="https://github.com/JiangWeixian/ohmyc/releases/latest">
    <img src="packages/desktop/src-tauri/icons/mac-computer-128x128@2x.png" alt="Download OhMyC" width="128" />
  </a>
</p>

# OhMyC

[![GitHub release](https://img.shields.io/github/v/release/JiangWeixian/ohmyc?include_prereleases&style=flat-square)](https://github.com/JiangWeixian/ohmyc/releases)
[![CI](https://github.com/JiangWeixian/ohmyc/actions/workflows/ci.yml/badge.svg)](https://github.com/JiangWeixian/ohmyc/actions/workflows/ci.yml)

[中文说明](README.zh-CN.md)

OhMyC shows you what your AI coding tools have been up to. Claude Code, Codex,
and OpenCode each keep their own records; OhMyC puts them in one window: what
ran, when, how many tokens it cost, which projects you actually spent time in.
It also lists the agents, skills, commands, and plugins sitting on your machine.
Your session history stays on your computer.

<p align="center">
  <a href="https://github.com/JiangWeixian/ohmyc/releases/latest">
    <img src="docs/images/ohmyc-feature-overview-no-shadow.png" alt="OhMyC Monitor, Timeline, and the menu bar popover" width="100%" />
  </a>
</p>

## Getting started

Three steps, and the next session you run shows up in the app.

### 1. Download and install

Grab the newest build from the
[Releases page](https://github.com/JiangWeixian/ohmyc/releases/latest), install
it, and launch **OhMyC**.

### 2. Install the plugin for your agent

OhMyC opens on **Monitor not connected**, because nothing is recording your
sessions yet. That job belongs to a plugin. Install the one for the tool you
use:

**Claude Code**

```text
/plugin marketplace add JiangWeixian/ohmyc-plugins
/plugin install timeline@ohmyc
```

**Codex**

```bash
codex plugin marketplace add JiangWeixian/ohmyc-plugins
```

Then run `codex`, open `/plugins`, and install **OhMyC Timeline** from the
`ohmyc` marketplace.

**OpenCode** — add the package to your `opencode.json`:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "plugin": ["@ohmyc/timeline-plugin"]
}
```

Full details, requirements, and configuration:
[ohmyc-plugins](https://github.com/JiangWeixian/ohmyc-plugins).

### 3. Click Check again

Return to OhMyC and click **Check again**. Once setup finishes, the app opens
Timeline. New sessions appear in Timeline and Monitor automatically.

To opt into automatic Timeline updates with OhMyC releases, open **⌘K → Updates →
Timeline plugin**. Select eligible Codex, OpenCode or Antigravity Desktop
installations and click **Manage selected**. Choose **Stop managing** there
to turn off updates for an installation.

Nothing showing up? See
[when something looks wrong](#when-something-looks-wrong) below.

### Moving from `@ohmyc/cli`

Keep your existing database and `OHMYC_HOME` and `AGENT_HOME` settings.
If your Claude directory differs from `~/.claude`, set `OHMYC_CLAUDE_HOME`
for the desktop app to the same directory the plugin uses.

If you registered the old local plugin, run `ohmyc dashboard --uninstall`
with that installation **before** removing the npm package. This removes
the legacy registration and keeps your history. Use the marketplace in
step 2 for new sessions. Avoid running both registrations at once.

For historical imports, keep your existing `ohmyc dashboard --sync` until
you have a [Timeline plugin](https://github.com/JiangWeixian/ohmyc-plugins)
installation containing `dist/maintenance.mjs` (not included in 2.2.3).
From that plugin directory run `node dist/maintenance.mjs sync` and
`node dist/maintenance.mjs doctor`. If the old CLI is gone, use
`node dist/maintenance.mjs uninstall` to remove its registration.
Once verified, remove `@ohmyc/cli` with the package manager and scope
you originally used, for example `npm uninstall -g @ohmyc/cli`.

## Around the app

| Screen | What it is for |
| --- | --- |
| **Timeline** | The default view. Browse days and projects down to individual sessions and turns. |
| **Monitor** | Recent activity at a glance. |
| **Quota** | Check usage limits and reset times for connected providers. |
| **Explorer** | The agents, skills, commands, and plugins on this machine. |
| **Settings** | Configure quota polling, the menu bar layout, and the assistant panel. |
| **Menu bar** (Mac) | Check activity and quota without opening the main window. |

Press **⌘K** to switch theme (Monitor, Phosphor Mono, Amber CRT, Retro Wave,
Cyberpunk) and pick calm or expressive intensity. To move around: `g m`
Monitor, `g t` Timeline, `g q` Quota, `g a` Agents, `g s` Skills, `g c` Commands,
and `g p` Plugins.

## Your data

OhMyC stores your timeline in `~/.config/ohmyc/timeline.db` by default.
Set `OHMYC_HOME` to use another data directory. Your coding tools keep their
own transcripts separately.

Quota checks contact the configured providers. The desktop app checks GitHub
Releases for updates.

<details>
<summary>Where Explorer goes looking</summary>

| Source | Paths |
| --- | --- |
| Claude | `~/.claude/`, project `.claude/` |
| Codex | `~/.codex/`, project `.codex/` |
| OpenCode | `~/.config/opencode/` (or Application Support on Mac), project `.opencode/` |
| Shared skills | `~/.agents/skills/`, project `.agents/skills/` |

A skill under `.agents` can belong to more than one tool, so it may show
several origins (codex and opencode, say).

</details>

## When something looks wrong

| What you see | What to do |
| --- | --- |
| Monitor not connected | Finish step 2, then click **Check again** |
| Timeline is empty | The plugin records sessions as they finish, so run one after installing it |
| Explorer is empty | Check that the folders above exist, and clear the source filter |

Still stuck? Open an
[issue](https://github.com/JiangWeixian/ohmyc/issues) and say which agent you
use, what you did, and what you saw.

---

Built with love =^._.^=
