# macOS desktop and assistant panel

Open the dashboard from the menu bar, enable the floating assistant, see a T3 Code thread update, try Chinese key feedback and close the loaded panel twice without losing the main window.

## Sub-features

- `native-open` opens the dashboard and checks the SQLite store through native IPC.
- `native-t3` shows a running session and refreshes its title while the panel stays open.
- `native-queue` follows a T3 task from active work through completion, unread notification and a visit in T3.
- `native-receipts` checks independent Antigravity side replies and a Codex follow-up.
- `native-ime` highlights a composing key and displays the committed characters once.
- `native-close` removes the floating window and socket, then reopens and closes the panel.

## How to get to it (user POV)

- Choose Open OhMyC in the menu bar popover.
- Open Settings, enable Show the assistant panel and choose Keycaps.
- In Mini choose Agent quotas, then T3 Code. In Settings use Try key display.
- Click the waveform while the task is running. After completion open the bell, visit the thread in T3 and return to the waveform.
- Mark an Antigravity side result viewed, then its main result. Follow up in a Codex conversation with an unread result.
- Turn Show the assistant panel off, on and off again.

## Driving it with native.py

Preconditions:

- Follow the native build instructions in [the E2E playbook](../playbooks/e2e.md). Run `.agents/skills/verify-ohmyc/native.py all` from the repository root. Use a logged-in macOS desktop with localhost port 1420 free on IPv4 and IPv6. The driver creates a new SQLite store and a synthetic T3 Code v2 database.
- `all` runs `lifecycle` and `queue` in separate private instances. Both open the panel and inspect T3. Only the first changes keyboard settings and tests reopening. The second waits for the T3 watcher without relying on a background Settings webview.
- Leave Global off. This suite needs neither Input Monitoring nor credentials.

- **Open.** Use the debug popover's Open OhMyC button. Require Primary navigation. Every webview must report zero Timeline sessions and the exact sync timestamp seeded by the driver before interacting with that view.
- **Enable.** Click the Settings switch. Require one new on-screen floating window for this PID, a live socket path and enabled settings.
- **Inspect.** Open Agent quotas and select T3 Code, 1 session. Require the running count and Native verification thread title.
- **Compose.** Click Keycaps, change Input appearance from System to Dark, enable Mouse clicks and focus Try key display. Verify a synthetic right click in the dark palette and dispatch WebKit composition events. Require the N key to be down before committing 你好, one copy of the text in the dark keycap style and automatic clearing. Check the saved appearance on reopen. No real keystrokes are recorded.
- **Refresh.** Advance the fixture to another run. Wait for Updated verification thread in the already open panel.
- **Close and reopen.** Disable the panel after WebKit has rendered the update. Require the window and socket to disappear. Enable it again and confirm the updated title, then disable it again. Require another successful timeline read from the same process.
- **Track a task.** Click the waveform. Require one Working row and no unread replies. Complete the run with a final assistant message in the isolated T3 projection. Require the same row to show `Replied · Verification complete`, a mark-viewed control, an inactive Mini cursor and a bell count of one.
- **Visit.** Open the bell. Check the same session ID and preview. Advance the fixture’s `lastVisitedAt` to the completion time. Require an empty bell and `No tasks.` in the waveform. Allow a native watcher poll for each change.
- **Side results.** Send a main reply and a later failed side question to the isolated event socket. Require a single row and bell count of one. Mark the failure viewed. The parent must still show the Chinese reply preview in both the queue and bell. Mark that viewed and require an empty queue.
- **Follow up.** Send an interrupted Codex result, then a `promptSubmitted` event. Require both counts to return to zero. Check that only the previous turn has a receipt for Codex.
- **Proof.** Check `events.ndjson` against `run.json`. In the queue run, require `queue-working`, `queue-unread`, `bell-unread` and `queue-cleared` in order. The final `receipts` record must distinguish parent, side and Codex turns. In the lifecycle run, both close steps need empty floating-window lists, disabled settings and no socket. The last event must be `responsive`. Keep the process exit and `desktop.log` on failure.

## Gotchas

- Socket fixtures test the native receiver and visible controls. They do not launch the actual hosts, test plugin installation or send prompts.
- An empty window closed immediately misses observers installed by a loaded WebKit view. Keep the full journey even if the Rust panel-close smoke test passes.
- The driver synthesizes input events inside WKWebView. It does not switch the hardware input source, grant permissions, monitor other apps, open external links or click the actual menu bar icon.
- For an optional read-only check with a real local T3 Code session running, use `cargo test -p ohmyc-desktop --lib assistant::agents::t3code::tests::live_snapshot_read_only -- --ignored --exact`. Require one passing test. Foreground switching and live IME input require separate checks on an unlocked desktop.
- An occupied port, missing build, WindowServer failure, absent fixture or premature process exit fails the run. Leave the existing process alone.
