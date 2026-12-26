# End-to-end verification

Use the [feature map](../features/README.md) to select the relevant journeys. Report browser, CLI and macOS native results separately. Each helper owns its data.

## Local isolation

Follow the [local isolation rules](../SKILL.md#local-isolation). Use the helpers below and their temporary homes. Never start the desktop app directly. If a guard fails, stop and report it. The local CLI and native journeys use an empty Timeline database. T3 state comes from a separate scratch SQLite database.

## Launch

Run from the checkout root on macOS or Linux with Git, Node 22.13+ (tested on 22.22.2), pnpm 10.15.1, Python 3.9+ with SQLite and PTY support, and `jq` on PATH. On a fresh checkout install dependencies and Chromium. Rebuild the CLI and its dependencies after source changes.

```sh
pnpm install --frozen-lockfile
pnpm --filter @ohmyc/ui exec playwright install chromium
pnpm --filter '@ohmyc/cli...' build
V=.agents/skills/verify-ohmyc
"$V/ui.mjs" doctor
"$V/dashboard.py" doctor
```

Each journey starts and tears down its own instance or browser context. Wait for `PASS doctor` and exit 0. No signed-in provider, installed desktop app or existing database is needed.

- The UI helper starts the repository's `packages/ui/e2e/vite.config.ts` on a free loopback port and launches headless Chromium. The E2E bootstrap mounts the React App with browser routing, bundled fonts, fixture data, mock transport and Tauri stubs. Each journey has a new browser context. The helper blocks off-origin page requests and service workers.
- The CLI helper runs `node packages/cli/dist/index.mjs` from an empty temporary home with a separate PTY for each invocation. It sets `HOME`, `AGENT_HOME`, `CLAUDE_CONFIG_DIR` and `OHMYC_HOME` there. After preflight, `all` seeds one unrelated plugin. The real `dashboard --install` creates the schema and records a first sync with zero sessions.

For [native macOS verification](../features/native.md) use a logged-in WindowServer session, `/usr/bin/sandbox-exec`, Swift compiler and the pinned Rust toolchain. Build from the checkout root after installing dependencies. Confirm Rust matches `rust-toolchain.toml`. Leave existing apps alone and do not start `pnpm desktop` alongside the helper.

```sh
rustup show active-toolchain
pnpm --filter '@ohmyc/cli...' build
pnpm --filter @ohmyc/desktop build
cargo build -p ohmyc-desktop --bin ohmyc-desktop
.agents/skills/verify-ohmyc/native.py doctor
.agents/skills/verify-ohmyc/native.py all
```

The helper starts the actual debug binary with an isolated home and quota polling disabled. A non-executable placeholder comes first on the private PATH so discovery stops before system fallbacks. The macOS sandbox denies execution of other binaries named `claude` and writes to `.jsonl` paths by the desktop process and descendants. Never remove these protections to get a passing result. It serves the desktop build at the configured localhost dev URL, injects the DOM driver into the in-memory HTML and restricts page resources to local content. The Rust commands, WKWebViews, OS windows and file watchers are real. A synthetic T3 Code database, isolated socket events and WebKit composition events supply inputs. The debug popover opens automatically. These tests do not cover packaged updates, provider network services or macOS permission prompts.

## Doctor

After an unexpected result, run the matching `doctor` command again before the next drive. Each drive repeats its health checks before interacting with the app.

- UI checks the bound server address, title `OhMyC E2E`, Timeline URL, `Primary` navigation and a searchable `Review Agent` in the command palette. Confirm the head and actual listener in `run.json`. Never attach to an existing dev server.
- CLI checks `jq`, the built CLI version against the package, the four dashboard flags in help and that the home is still empty. The product's `dashboard --doctor` can initialize a database. Only run it inside the seeded journey.
- Native doctor checks the empty store and exact CLI sync timestamp through IPC before clicking controls in each webview and captures the process’s baseline floating windows. Each full run repeats this preflight.

## Drive

Use one command per feature or run both portable suites. Keep the working directory at the repository root.

```sh
V=.agents/skills/verify-ohmyc
"$V/ui.mjs" all
"$V/dashboard.py" all
```

For CLI packaging or dependency changes, run `"$V/dashboard.py" package` after building. It packs the CLI with pnpm, installs it with npm in a temporary consumer project and repeats the local CLI journeys. It requires registry access for production dependencies. Check that shared stays private, timeline remains publishable and the CLI uses the bundled plugin without installing separate OhMyC packages.

On a GitHub-hosted runner only, `"$V/dashboard.py" ci-transcript` adds the [import and growth checks](../features/sync.md). It requires `GITHUB_ACTIONS=true` and `RUNNER_ENVIRONMENT=github-hosted` from the runner. If needed, pass the job’s `runner.environment` context as `RUNNER_ENVIRONMENT`. Never set these flags locally. Report this check separately from local `all` and ordinary CI unit tests.

Follow the map for individual entries. Drive navigation links, keyboard shortcuts, `[cmdk-input]` and theme cards through Playwright. Use the compiled CLI's public flags. Change only fixture inputs. Never write application-owned state to simulate success.

## Evidence

All helpers print `Evidence:` and a unique directory under the OS temporary directory. Keep `run.json` with the revision and scratch path. Record any local changes alongside the revision. Copy proof elsewhere before system temp cleanup if it must be archived.

- UI writes `ohmyc-ui-proof-*` with one Playwright trace per journey and a PNG plus title, URL and ARIA snapshot per entry. Theme snapshots include DOM and local storage values. Inspect actions with `pnpm --filter @ohmyc/ui exec playwright show-trace "$UI_PROOF/agents.zip"` after setting `UI_PROOF` to the printed absolute directory. Check failure logs and page errors.
- CLI writes `ohmyc-cli-proof-*` with command arguments, stdout, stderr, exit status, registry copies and read-only SQLite snapshots after process exit. Compare row counts, integrity and both sync timestamps with the command logs. The hosted-only mode also saves synthetic inputs for byte offset checks.
- Report each missing entry, failed assertion or warning with the command, expected result, actual result and proof path. Missing or stale sync times fail verification.
- Native writes `ohmyc-native-proof-*` with the process ID, sync timestamp, CLI log, desktop output and ordered `events.jsonl` including window IDs, persisted settings and socket observations.

## Cleanup

The native helper stops only its own process group, closes both loopback listeners and deletes the scratch home and Swift probe. Confirm port 1420 is released and the recorded process has exited. The UI helper closes its contexts, browser and Vite server and removes its private cache in teardown. The CLI waits for its children and deletes the entire temporary home. Proof lives outside both scratch directories. After exit, check that each `run.json` scratch path is gone, the recorded UI PID has released its listener and the evidence still opens. After interruption verify process ownership before stopping only the recorded run. Never kill by name or remove shared profiles, caches or evidence.

## Helpers

- `.agents/skills/verify-ohmyc/ui.mjs` accepts `doctor`, `setup`, `agents`, `appearance` or `all`.
- `.agents/skills/verify-ohmyc/dashboard.py` accepts `doctor`, `all`, `package` or hosted-only `ci-transcript`. Registration and sync share a lifecycle, so run them together.
- `.agents/skills/verify-ohmyc/native.py` accepts `doctor`, `lifecycle`, `queue` or `all`. The last runs both journeys serially with separate processes, health checks and evidence paths. It loads `native.js` into the webviews. The module is only for this runner.
