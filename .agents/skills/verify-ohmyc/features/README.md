# OhMyC verification map

Read the [launch and evidence instructions](../playbooks/e2e.md) first. This map covers browser journeys, the local CLI and native macOS windows.

## Baseline preconditions

- Run from the checkout root after the documented build. Require the matching helper's `PASS doctor`.
- Use only the helper-owned listener, browser contexts and temporary homes. Run the macOS journey serially because the desktop debug URL uses port 1420.
- Start UI journeys with the `ready` fixture. CLI journeys share an empty home within one run. Keep local runs free of Claude transcripts. Only a GitHub-hosted runner may exercise transcript growth.

## Driving conventions

- Run the command in the feature's preconditions once. It performs all listed actions in order. CLI flags below describe subprocesses inside the helper. Never replay them against a personal home.
- Use visible names, routes, shortcuts and stable test IDs. Scenario URLs select starting data only.
- For a related change, drive every listed entry point. Keep fixture IPC and native results separate.

## Proof and skip reporting

Pair each entry with its trace and result snapshot or command log and stored state. Include the revision and absolute evidence path. Mark a missing prerequisite as a failure with the attempted command and reason. Mark subsequent unreached steps as unverified. Keep evidence after teardown.

## Feature entry contract

Use an H1 and a short description followed by four H2s. List IDs under `Sub-features`, user routes under `How to get to it (user POV)`, preconditions and labeled action/result pairs under `Driving it with <harness>`, then failure traps under `Gotchas`.

## Features

- [Connection gate](setup.md) covers initial connection diagnostics and the connected redirect.
- [Agent list](agents.md) covers navigation, search and empty results.
- [Appearance](appearance.md) covers browser theme selection and reload.
- [Plugin registration](registration.md) covers install, diagnostics, removal and damaged files.
- [Timeline sync](sync.md) covers empty-store sync and replay locally, plus transcript growth on hosted CI.
- [Native macOS](native.md) covers the popover, T3 task queue, unread bell, visits, Antigravity and Codex read receipts, Chinese key feedback and panel lifecycle.
