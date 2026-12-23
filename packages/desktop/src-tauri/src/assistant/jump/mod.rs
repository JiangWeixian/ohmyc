//! Route a click to its host and verify that the session is still there.
#[cfg(target_os = "macos")]
pub(super) mod ghostty;
#[cfg(any(test, target_os = "macos"))]
mod tmux;
#[cfg(target_os = "macos")]
use super::agents::{antigravity, claude, codex, t3code};
#[cfg(target_os = "macos")]
use ohmyc_core::assistant::{AssistantAgentId, SessionKey};
#[cfg(any(test, target_os = "macos"))]
use ohmyc_core::assistant::{JumpOutcome, SessionLocator};

#[cfg(target_os = "macos")]
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

/// Runs a program and returns its stdout when it exits successfully.
pub trait Runner {
    fn run(&self, program: &str, args: &[&str]) -> Option<String>;
}

/// The parts of the desktop the jump touches.
pub trait Desktop {
    /// Bring the app owning `pid` to the front. False when it cannot be.
    fn activate(&self, pid: i32) -> bool;
    fn frontmost_pid(&self) -> Option<i32>;
    fn wait_ms(&self, ms: u64);
    /// Raise and confirm a specific Ghostty window and terminal split.
    fn focus_ghostty_terminal(&self, _window_id: &str, _terminal_id: &str) -> bool {
        false
    }
}

/// Lets one jump run at a time, and only the newest request. Two jumps
/// running together would fight over the tmux client and the foreground
/// window, and whichever finished last would win regardless of click order.
#[derive(Default)]
pub struct JumpGate {
    latest: std::sync::atomic::AtomicU64,
    running: std::sync::Mutex<()>,
}

impl JumpGate {
    /// Run `jump` once every earlier jump has finished. Returns `None`
    /// without running it when a newer request arrived while waiting.
    pub fn run<T>(&self, jump: impl FnOnce() -> T) -> Option<T> {
        use std::sync::atomic::Ordering;
        let ticket = self.latest.fetch_add(1, Ordering::SeqCst) + 1;
        let _running = self.running.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        (self.latest.load(Ordering::SeqCst) == ticket).then(jump)
    }
}

#[cfg(target_os = "macos")]
pub(super) fn activate_app(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_some_and(|app| app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows))
}

#[cfg(target_os = "macos")]
pub(super) fn frontmost_bundle_id() -> Option<String> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.bundleIdentifier())
        .map(|id| id.to_string())
}

#[cfg(target_os = "macos")]
pub(super) fn frontmost_pid() -> Option<i32> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier())
}

#[cfg(target_os = "macos")]
pub(super) fn open(
    key: &SessionKey,
    current_locator: impl Fn() -> Option<SessionLocator>,
    restore_focus: impl FnOnce(),
) -> JumpOutcome {
    // A first click may wait for macOS consent. Keep the store available to the watchers.
    let stored = current_locator();
    let on_demand = stored.is_none();
    let locator = match stored {
        Some(locator) => locator,
        None if key.agent == AssistantAgentId::Claude => {
            match claude::direct_pid(&key.session_id)
                .ok_or("No unique active Claude session")
                .and_then(ghostty::binding_on_click)
            {
                Ok(locator) => locator,
                Err(reason) => return JumpOutcome::Unavailable { reason: reason.into() },
            }
        }
        None => {
            return JumpOutcome::Unavailable {
                reason: "No active session attached".into(),
            }
        }
    };
    let outcome = match &locator {
        SessionLocator::TmuxPane {
            socket_path,
            pane_id,
            client_pid,
            client_tty,
            host_pid,
            host_bundle_id,
            host_window_id,
            host_terminal_id,
            ..
        } => {
            if !client_is_alive(*client_pid) {
                return JumpOutcome::Unavailable {
                    reason: "The session's client has closed".to_string(),
                };
            }
            let claude_matches_pane = || {
                key.agent != AssistantAgentId::Claude
                    || claude::matches_pane(
                        &System,
                        tmux_program(),
                        socket_path.as_deref(),
                        pane_id,
                        *client_pid,
                        &key.session_id,
                    )
            };
            if !claude_matches_pane() {
                return JumpOutcome::Unconfirmed {
                    reason: "This pane no longer shows the Claude session".to_string(),
                };
            }
            let target = tmux::TmuxTarget {
                socket_path: socket_path.as_deref(),
                pane_id,
                client_tty: client_tty.as_deref(),
                host_pid: *host_pid,
                host_bundle_id: host_bundle_id.as_deref(),
                host_window_id: host_window_id.as_deref(),
                host_terminal_id: host_terminal_id.as_deref(),
            };
            confirm_tmux(
                &locator,
                || tmux::focus_pane(&target, tmux_program(), &System, &System),
                current_locator,
                || client_is_alive(*client_pid) && claude_matches_pane(),
            )
        }
        SessionLocator::Attached if key.agent == AssistantAgentId::T3Code => t3code::jump(&key.session_id, &System),
        SessionLocator::Attached if key.agent == AssistantAgentId::Antigravity => antigravity::jump(&key.session_id),
        SessionLocator::CodexThread { thread_id } => match codex_log_root() {
            Some(root) => codex::jump_to_codex_thread(thread_id, &root, &System, &System),
            None => JumpOutcome::Unavailable {
                reason: "Codex logs could not be located".to_string(),
            },
        },
        SessionLocator::GhosttyTerminal { client_pid, .. } if key.agent == AssistantAgentId::Claude => {
            if on_demand && claude::direct_pid(&key.session_id) != Some(*client_pid) {
                return JumpOutcome::Unconfirmed {
                    reason: "The Claude session changed while waiting for access".into(),
                };
            }
            ghostty::jump(&locator, || {
                let current = current_locator();
                // The silent watcher may not have caught up with a new grant yet.
                (current.as_ref() == Some(&locator) || (on_demand && current.is_none()))
                    && claude::matches_direct_session(*client_pid, &key.session_id)
            })
        }
        _ => JumpOutcome::Unavailable {
            reason: "No active session attached".to_string(),
        },
    };
    match &outcome {
        JumpOutcome::Confirmed => {}
        JumpOutcome::Unconfirmed { .. }
            if matches!(key.agent, AssistantAgentId::Antigravity | AssistantAgentId::T3Code) => {}
        _ => restore_focus(),
    }
    outcome
}

#[cfg(any(test, target_os = "macos"))]
fn confirm_tmux(
    original: &SessionLocator,
    focus: impl FnOnce() -> Result<(), JumpOutcome>,
    current: impl FnOnce() -> Option<SessionLocator>,
    client_matches: impl FnOnce() -> bool,
) -> JumpOutcome {
    if let Err(outcome) = focus() {
        return outcome;
    }
    // Check the latest binding after the system calls, not before focusing.
    // A newer heartbeat alone does not invalidate the same client's pane.
    if client_matches() && current().is_some_and(|now| now.same_tmux_binding(original)) {
        JumpOutcome::Confirmed
    } else {
        JumpOutcome::Unconfirmed {
            reason: "The pane is in front, but it no longer shows this session".into(),
        }
    }
}

#[cfg(target_os = "macos")]
struct System;

#[cfg(target_os = "macos")]
impl Runner for System {
    fn run(&self, program: &str, args: &[&str]) -> Option<String> {
        let output = std::process::Command::new(program).args(args).output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

#[cfg(target_os = "macos")]
impl Desktop for System {
    fn activate(&self, pid: i32) -> bool {
        activate_app(pid)
    }
    fn frontmost_pid(&self) -> Option<i32> {
        frontmost_pid()
    }
    fn focus_ghostty_terminal(&self, window_id: &str, terminal_id: &str) -> bool {
        ghostty::focus_ghostty_terminal(window_id, terminal_id)
    }
    fn wait_ms(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

#[cfg(target_os = "macos")]
impl codex::CodexHost for System {
    fn frontmost_bundle_id(&self) -> Option<String> {
        frontmost_bundle_id()
    }
}

#[cfg(target_os = "macos")]
fn codex_log_root() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/com.openai.codex"))
}

/// A GUI app's PATH rarely includes Homebrew, so look where tmux lives.
#[cfg(target_os = "macos")]
fn tmux_program() -> &'static str {
    ["/opt/homebrew/bin/tmux", "/usr/local/bin/tmux", "/usr/bin/tmux"]
        .into_iter()
        .find(|path| std::path::Path::new(path).exists())
        .unwrap_or("tmux")
}

#[cfg(target_os = "macos")]
fn client_is_alive(pid: i32) -> bool {
    pid > 0 && System.run("/bin/kill", &["-0", &pid.to_string()]).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn a_missing_locator_leaves_keyboard_focus_alone() {
        let key = SessionKey {
            agent: AssistantAgentId::Opencode,
            session_id: "closed".into(),
        };
        let outcome = open(&key, || None, || panic!("no app was raised"));
        assert!(matches!(outcome, JumpOutcome::Unavailable { .. }));
    }

    fn pane(pid: i32, timestamp: i64) -> SessionLocator {
        SessionLocator::TmuxPane {
            socket_path: None,
            pane_id: "%7".into(),
            client_pid: pid,
            bound_at_ms: timestamp,
            client_tty: None,
            host_pid: None,
            host_bundle_id: None,
            host_window_id: None,
            host_terminal_id: None,
        }
    }

    #[test]
    fn a_reused_pane_or_a_closed_client_cannot_confirm_the_clicked_turn() {
        let original = pane(42, 1);
        let owner = std::cell::Cell::new(42);
        let outcome = confirm_tmux(
            &original,
            || {
                owner.set(77);
                Ok(())
            },
            || Some(pane(owner.get(), 2)),
            || true,
        );
        assert!(matches!(outcome, JumpOutcome::Unconfirmed { .. }));
        let closed = confirm_tmux(&original, || Ok(()), || Some(pane(42, 2)), || false);
        assert!(matches!(closed, JumpOutcome::Unconfirmed { .. }));
    }

    #[test]
    fn a_heartbeat_preserves_the_same_pane_but_cannot_override_a_failed_focus() {
        let current = || Some(pane(42, 2));
        assert_eq!(
            confirm_tmux(&pane(42, 1), || Ok(()), current, || true),
            JumpOutcome::Confirmed
        );
        let failed = JumpOutcome::Unavailable {
            reason: "detached".into(),
        };
        assert_eq!(
            confirm_tmux(&pane(42, 1), || Err(failed.clone()), current, || true),
            failed
        );
    }

    #[test]
    fn jumps_run_one_at_a_time_and_a_superseded_one_is_skipped() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{mpsc, Arc};

        let gate = Arc::new(JumpGate::default());
        let active = Arc::new(AtomicUsize::new(0));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();

        let first = {
            let (gate, active) = (gate.clone(), active.clone());
            std::thread::spawn(move || {
                gate.run(|| {
                    active.fetch_add(1, Ordering::SeqCst);
                    entered_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                    active.fetch_sub(1, Ordering::SeqCst);
                    "first"
                })
            })
        };
        entered_rx.recv().unwrap();

        // Two more clicks while the first jump is still running.
        let spawn_waiter = |name: &'static str| {
            let (gate, active) = (gate.clone(), active.clone());
            std::thread::spawn(move || {
                gate.run(|| {
                    assert_eq!(active.load(Ordering::SeqCst), 0, "no jump overlaps another");
                    name
                })
            })
        };
        let second = spawn_waiter("second");
        while gate.latest.load(Ordering::SeqCst) < 2 {
            std::thread::yield_now();
        }
        let third = spawn_waiter("third");
        while gate.latest.load(Ordering::SeqCst) < 3 {
            std::thread::yield_now();
        }

        release_tx.send(()).unwrap();
        assert_eq!(first.join().unwrap(), Some("first"));
        assert_eq!(second.join().unwrap(), None, "superseded by the third click");
        assert_eq!(third.join().unwrap(), Some("third"));
    }
}
