//! Route a click to its host and verify that the session is still there.
#[cfg(target_os = "macos")]
pub(super) mod ghostty;
pub mod tmux;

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

#[cfg(test)]
mod tests {
    use super::JumpGate;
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
