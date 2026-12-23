<p align="center">
  <a href="https://github.com/JiangWeixian/ohmyc/releases/latest">
    <img src="packages/desktop/src-tauri/icons/mac-computer-128x128@2x.png" alt="下载 OhMyC" width="128" />
  </a>
</p>

# OhMyC

[![GitHub release](https://img.shields.io/github/v/release/JiangWeixian/ohmyc?include_prereleases&style=flat-square)](https://github.com/JiangWeixian/ohmyc/releases)
[![CI](https://github.com/JiangWeixian/ohmyc/actions/workflows/ci.yml/badge.svg)](https://github.com/JiangWeixian/ohmyc/actions/workflows/ci.yml)

[English](README.md)

OhMyC 让你看见自己的 AI 编程工具都干了些什么。Claude Code、Codex、OpenCode 各记
各的，OhMyC 把它们放进同一个窗口：跑了什么、什么时候跑的、花了多少 token、时间
都花在哪些项目上，顺带列出本机装的 agents、skills、commands、plugins。会话记录保存在本机。

<p align="center">
  <a href="https://github.com/JiangWeixian/ohmyc/releases/latest">
    <img src="docs/images/ohmyc-feature-overview-no-shadow.png" alt="OhMyC 的 Monitor、Timeline 和菜单栏面板" width="100%" />
  </a>
</p>

## 上手

三步，装完之后你跑的下一次会话就会出现在应用里。

### 1. 下载安装

去 [Releases 页面](https://github.com/JiangWeixian/ohmyc/releases/latest) 下最新
的包，装好，打开 **OhMyC**。

### 2. 给你的 agent 装插件

刚打开会停在 **Monitor not connected**，因为还没有东西在记录你的会话——干这活的
是插件。装你在用的那个：

**Claude Code**

```text
/plugin marketplace add JiangWeixian/ohmyc-plugins
/plugin install timeline@ohmyc
```

**Codex**

```bash
codex plugin marketplace add JiangWeixian/ohmyc-plugins
```

然后运行 `codex`，打开 `/plugins`，从 `ohmyc` 市场里装 **OhMyC Timeline**。

**OpenCode** —— 把包名加进 `opencode.json`：

```json
{
  "$schema": "https://opencode.ai/config.json",
  "plugin": ["@ohmyc/timeline-plugin"]
}
```

详细说明、依赖和配置项都在
[ohmyc-plugins](https://github.com/JiangWeixian/ohmyc-plugins)。

### 3. 点 Check again

回到 OhMyC，点 **Check again**。设置完成后会打开 Timeline，之后的新会话会自动
出现在 Timeline 和 Monitor 里。

还是什么都没有？看下面的[看着不对劲的时候](#看着不对劲的时候)。

## 各个界面

| 界面 | 用来干嘛 |
| --- | --- |
| **Timeline** | 默认打开这一页。按天、按项目查看单个会话和回合 |
| **Monitor** | 一眼看最近在忙什么 |
| **Quota** | 查看各服务商的额度使用情况和重置时间 |
| **Explorer** | 本机的 agents、skills、commands、plugins |
| **Settings** | 设置额度查询、菜单栏布局和助手面板 |
| **菜单栏**（Mac） | 不打开主窗口也能查看活动和额度 |

按 **⌘K** 换主题（Monitor、Phosphor Mono、Amber CRT、Retro Wave、Cyberpunk），
以及 calm / expressive 两档强度。跳转快捷键：`g m` Monitor、`g t` Timeline、
`g q` Quota、`g a` Agents、`g s` Skills、`g c` Commands、`g p` Plugins。

## 你的数据

OhMyC 默认把时间线存到 `~/.config/ohmyc/timeline.db`。可以通过 `OHMYC_HOME`
指定其他数据目录。各编程工具会另外保存自己的原始会话记录。

查询额度时，OhMyC 会访问已配置的服务商。桌面应用会通过 GitHub Releases 检查更新。

<details>
<summary>Explorer 会去翻哪些目录</summary>

| 来源 | 路径 |
| --- | --- |
| Claude | `~/.claude/`、项目 `.claude/` |
| Codex | `~/.codex/`、项目 `.codex/` |
| OpenCode | `~/.config/opencode/`（Mac 上也可能在 Application Support）、项目 `.opencode/` |
| 共享 skills | `~/.agents/skills/`、项目 `.agents/skills/` |

`.agents` 下的 skill 可能同时属于多个工具，所以会带好几个来源标记（比如 codex
和 opencode）。

</details>

## 看着不对劲的时候

| 你看到的 | 怎么办 |
| --- | --- |
| Monitor not connected | 把第 2 步做完，再点一次 **Check again** |
| Timeline 是空的 | 插件是在会话结束时记录的，装完之后得再跑一次会话 |
| Explorer 是空的 | 确认上面那些目录在，再把 source 过滤清掉 |

还是不行就去提
[issue](https://github.com/JiangWeixian/ohmyc/issues)，说清楚你用的哪个 agent、
做了什么、看到了什么。

---

Built with love =^._.^=
