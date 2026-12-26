# Agent list

A user can reach the Agents list through navigation, a shortcut, the command palette, a named result or a direct route, and can distinguish an empty list from a loading screen.

## Sub-features

- `agents-rail` opens the list from the navigation rail.
- `agents-shortcut` and `agents-legacy` use the two-key shortcuts.
- `agents-palette` invokes the Agents command.
- `agents-search` selects a named agent result.
- `agents-direct` opens the route directly.
- `agents-empty` shows the empty state.

## How to get to it (user POV)

- Expand the left rail and choose Agents, or press `g` then `a` or `e`.
- Open the command palette and choose Agents or search for Review Agent.
- Open `/explore/agents` with or without agent data.

## Driving it with Playwright

Preconditions:

- Run `.agents/skills/verify-ohmyc/ui.mjs agents`. Use a desktop pointer with reduced motion off for hover expansion. Begin each populated entry on Timeline with `Review Agent` and `Debug Agent` available.
- For **every populated entry** require `/explore/agents` and both exact names visible.

- **Rail.** Hover `Primary` and click `a[href="/explore/agents"]`.
- **Shortcuts.** Press `g` then `a` outside any editable field. Return to Timeline and repeat with `g` then `e`. Keep each pair within one second.
- **Palette.** Press `Meta+k`, fill `[cmdk-input]` with `Agents` and press Enter.
- **Named result.** Press `Control+k`, fill `[cmdk-input]` with `Review Agent` and click its `[cmdk-item]`.
- **Direct.** Visit `/explore/agents?scenario=ready`.
- **Empty.** Visit `/explore/agents?scenario=empty` and require the heading `No agents found`.
- **Proof.** Match the seven `agents-*.txt` and PNG pairs with the actions in `agents.zip`.

## Gotchas

- The named result proves navigation to the list. Agent detail contents and live provider discovery are outside this journey.
- Fail on missing seed names. A populated list reached by another path cannot satisfy an unreachable shortcut.
