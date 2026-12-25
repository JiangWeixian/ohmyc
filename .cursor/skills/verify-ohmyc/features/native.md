# macOS desktop and assistant panel

Open the dashboard from the menu bar, enable the floating assistant, see a T3 Code thread update, try Chinese key feedback and close the loaded panel twice without losing the main window.

## Sub-features

- `native-open` opens the dashboard and checks the CLI store through native IPC.
- `native-t3` shows a running session and refreshes its title while the panel stays open.
- `native-ime` highlights a composing key and displays the committed characters once.
- `native-close` removes the floating window and socket, then reopens and closes the panel.

## How to get to it (user POV)

- Choose Open OhMyC in the menu bar popover.
- Open Settings, enable Show the assistant panel and choose Keycaps.
- In Mini choose Agent quotas, then T3 Code. In Settings use Try key display.
- Turn Show the assistant panel off, on and off again.

## Driving it with native.py

Preconditions:

- Follow the native build instructions in [the skill](../SKILL.md). Run `.cursor/skills/verify-ohmyc/native.py all` from the repository root. Use a logged-in macOS desktop with localhost port 1420 free on IPv4 and IPv6. The driver creates a new CLI store and a synthetic T3 Code v2 database.
- Leave Global off. This suite needs neither Input Monitoring nor credentials.

- **Open.** Use the debug popover's Open OhMyC button. Require the seeded session ID in each webview, Primary navigation, one session and the exact sync timestamp written by the CLI.
- **Enable.** Click the Settings switch. Require one new on-screen floating window for this PID, a live socket path and enabled settings.
- **Inspect.** Open Agent quotas and select T3 Code, 1 session. Require the running count and Native verification thread title.
- **Compose.** Click Keycaps, focus Try key display and dispatch WebKit composition events. Require the N key to be down before committing 你好, one copy of the text after commit and automatic clearing. No real keystrokes are recorded.
- **Refresh.** Advance the fixture to another run. Wait for Updated verification thread in the already open panel.
- **Close and reopen.** Disable the panel after WebKit has rendered the update. Require the window and socket to disappear. Enable it again and confirm the updated title, then disable it again. Require another successful timeline read from the same process.
- **Proof.** Check `events.jsonl` against `run.json`. Both close steps need empty floating-window lists, disabled settings and no socket. The last event must be `responsive`. Keep the process exit and `desktop.log` on failure.

## Gotchas

- An empty window closed immediately misses observers installed by a loaded WebKit view. Keep the full journey even if the Rust panel-close smoke test passes.
- The driver synthesizes input events inside WKWebView. It does not switch the hardware input source, grant permissions, monitor other apps, open external links or click the actual menu bar icon.
- For an optional read-only check with a real local T3 Code session running, use `cargo test -p ohmyc-desktop --lib assistant::agents::t3code::tests::live_snapshot_read_only -- --ignored --exact`. Require one passing test. Foreground switching and live IME input require separate checks on an unlocked desktop.
- An occupied port, missing build, WindowServer failure, absent fixture or premature process exit fails the run. Leave the existing process alone.
