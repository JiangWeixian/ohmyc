//! Returning the user to the session they clicked, and proving it landed.
//! Marking a turn viewed depends on that proof, so every check here must
//! pass before `Confirmed`; anything unproven is `Unconfirmed`.

use ohmyc_core::assistant::JumpOutcome;

const FORMAT_TARGET: &str = "#{session_id}\t#{window_id}\t#{pane_id}";
const FORMAT_CLIENTS: &str = "#{client_name}\t#{client_tty}\t#{client_pid}\t#{client_flags}";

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

pub struct TmuxTarget<'a> {
    pub socket_path: Option<&'a str>,
    pub pane_id: &'a str,
    pub client_tty: Option<&'a str>,
    pub host_pid: Option<i32>,
    pub host_bundle_id: Option<&'a str>,
    pub host_window_id: Option<&'a str>,
    pub host_terminal_id: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Client {
    name: String,
    tty: String,
    pid: Option<i32>,
    focused: bool,
}

fn unconfirmed(reason: &str) -> JumpOutcome {
    JumpOutcome::Unconfirmed {
        reason: reason.to_string(),
    }
}

fn unavailable(reason: &str) -> JumpOutcome {
    JumpOutcome::Unavailable {
        reason: reason.to_string(),
    }
}

fn failed(reason: &str) -> JumpOutcome {
    JumpOutcome::Failed {
        reason: reason.to_string(),
    }
}

struct Tmux<'a, R: Runner> {
    runner: &'a R,
    program: &'a str,
    socket_path: Option<&'a str>,
}

impl<R: Runner> Tmux<'_, R> {
    fn run(&self, args: &[&str]) -> Option<String> {
        let mut full: Vec<&str> = Vec::with_capacity(args.len() + 2);
        if let Some(socket) = self.socket_path {
            full.extend(["-S", socket]);
        }
        full.extend_from_slice(args);
        self.runner.run(self.program, &full)
    }

    fn clients(&self, session: Option<&str>) -> Vec<Client> {
        match session {
            Some(id) => self.run(&["list-clients", "-t", id, "-F", FORMAT_CLIENTS]),
            None => self.run(&["list-clients", "-F", FORMAT_CLIENTS]),
        }
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            Some(Client {
                name: parts.next()?.to_string(),
                tty: parts.next()?.to_string(),
                pid: parts.next()?.parse().ok(),
                focused: parts.next()?.split(',').any(|flag| flag == "focused"),
            })
        })
        .collect()
    }
}

/// Switch the attached tmux client to the target pane, raise its terminal,
/// and verify: the terminal is frontmost, the tab showing the client has
/// focus, and the client's active pane is the target.
///
/// Whether that pane still shows the expected session is the caller's
/// check; it owns the bindings.
pub fn jump_to_tmux_pane<R: Runner, D: Desktop>(
    target: &TmuxTarget<'_>,
    tmux_program: &str,
    runner: &R,
    desktop: &D,
) -> JumpOutcome {
    let tmux = Tmux {
        runner,
        program: tmux_program,
        socket_path: target.socket_path,
    };
    let Some(triple) = tmux
        .run(&["display-message", "-p", "-t", target.pane_id, FORMAT_TARGET])
        .map(|out| out.trim().to_string())
        .filter(|out| out.split('\t').count() == 3)
    else {
        return unavailable("The tmux pane is gone");
    };
    let mut parts = triple.split('\t');
    let (session_id, window_id, pane_id) = (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    );

    // Without the original TTY, only a client already attached to this session is eligible.
    let clients = tmux.clients(target.client_tty.is_none().then_some(session_id));
    let client = match (clients.as_slice(), target.client_tty) {
        ([], _) => return unavailable("The tmux session is detached"),
        (all, Some(tty)) => match all.iter().find(|c| c.tty == tty) {
            Some(client) => client,
            None => return unconfirmed("The original tmux client is no longer attached"),
        },
        ([only], None) => only,
        _ => return unconfirmed("Several tmux clients are attached and none matches this session"),
    };

    let switched = tmux
        .run(&["switch-client", "-c", &client.name, "-t", session_id])
        .and_then(|_| tmux.run(&["select-window", "-t", window_id]))
        .and_then(|_| tmux.run(&["select-pane", "-t", pane_id]));
    if switched.is_none() {
        return failed("tmux refused to switch to the pane");
    }

    let Some(host_pid) = target
        .host_pid
        .or_else(|| client.pid.and_then(|pid| owning_app_pid(runner, pid)))
    else {
        return unconfirmed("Switched the pane, but the terminal app is unknown");
    };
    let ghostty_focused = match (target.host_bundle_id, target.host_window_id, target.host_terminal_id) {
        (Some("com.mitchellh.ghostty"), Some(win), Some(term)) => desktop.focus_ghostty_terminal(win, term),
        _ => false,
    };
    if !desktop.activate(host_pid) {
        return unconfirmed("Switched the pane, but the terminal could not be raised");
    }
    // Activation and the terminal's focus report to tmux are both async.
    let mut frontmost = false;
    let mut focused = ghostty_focused;
    for _ in 0..10 {
        frontmost = desktop.frontmost_pid() == Some(host_pid);
        if !focused {
            focused = tmux
                .clients(Some(session_id))
                .iter()
                .any(|c| c.name == client.name && c.focused);
        }
        if frontmost && focused {
            break;
        }
        desktop.wait_ms(60);
    }
    if !frontmost {
        return unconfirmed("Switched the pane, but the terminal did not come to the front");
    }
    if !focused {
        let focus_events_on = tmux
            .run(&["show-options", "-gqv", "focus-events"])
            .is_some_and(|v| v.trim() == "on");
        if !focus_events_on {
            return unconfirmed(
                "Switched the pane, but tmux focus-events is off (`set -g focus-events on` to verify active tab)",
            );
        }
        return unconfirmed("Switched the pane, but another terminal tab is in front");
    }
    let landed = tmux
        .run(&["display-message", "-c", &client.name, "-p", FORMAT_TARGET])
        .map(|out| out.trim().to_string());
    if landed.as_deref() != Some(triple.as_str()) {
        return unconfirmed("The terminal is in front, but tmux shows a different pane");
    }
    JumpOutcome::Confirmed
}

/// Walk up from a process to the app that owns its terminal: the last
/// ancestor before launchd.
fn owning_app_pid<R: Runner>(runner: &R, pid: i32) -> Option<i32> {
    let mut current = pid;
    for _ in 0..8 {
        let parent: i32 = runner
            .run("/bin/ps", &["-o", "ppid=", "-p", &current.to_string()])?
            .trim()
            .parse()
            .ok()?;
        if parent <= 1 {
            return (current != pid).then_some(current);
        }
        current = parent;
    }
    None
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

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    const TRIPLE: &str = "$1\t@4\t%7";

    struct Fake {
        clients: RefCell<Vec<&'static str>>,
        attached_session: &'static str,
        landed: &'static str,
        pane_exists: bool,
        calls: RefCell<Vec<String>>,
        frontmost: Cell<Option<i32>>,
        activates: bool,
        focus_events: &'static str,
        ghostty_focus_ok: bool,
    }

    impl Fake {
        fn new(clients: &[&'static str]) -> Self {
            Self {
                clients: RefCell::new(clients.to_vec()),
                attached_session: "$1",
                landed: TRIPLE,
                pane_exists: true,
                calls: RefCell::new(Vec::new()),
                frontmost: Cell::new(None),
                activates: true,
                focus_events: "on",
                ghostty_focus_ok: false,
            }
        }
    }

    impl Runner for Fake {
        fn run(&self, program: &str, args: &[&str]) -> Option<String> {
            self.calls.borrow_mut().push(format!("{program} {}", args.join(" ")));
            if program == "/bin/ps" {
                return Some(match args[3] {
                    "500" => "400".to_string(),
                    "400" => "77".to_string(),
                    _ => "1".to_string(),
                });
            }
            let args: Vec<&str> = args.iter().copied().filter(|a| *a != "-S" && *a != "/sock").collect();
            match args.as_slice() {
                ["display-message", "-p", "-t", ..] => self.pane_exists.then(|| format!("{TRIPLE}\n")),
                ["display-message", "-c", ..] => Some(format!("{}\n", self.landed)),
                ["list-clients", "-t", session, ..] if *session != self.attached_session => Some(String::new()),
                ["list-clients", ..] => Some(self.clients.borrow().join("\n")),
                ["show-options", "-gqv", "focus-events"] => Some(format!("{}\n", self.focus_events)),
                _ => Some(String::new()),
            }
        }
    }

    impl Desktop for Fake {
        fn activate(&self, pid: i32) -> bool {
            if self.activates {
                self.frontmost.set(Some(pid));
            }
            self.activates
        }
        fn frontmost_pid(&self) -> Option<i32> {
            self.frontmost.get()
        }
        fn wait_ms(&self, _ms: u64) {}
        fn focus_ghostty_terminal(&self, _window_id: &str, _terminal_id: &str) -> bool {
            self.ghostty_focus_ok
        }
    }

    fn target(tty: Option<&'static str>) -> TmuxTarget<'static> {
        TmuxTarget {
            socket_path: None,
            pane_id: "%7",
            client_tty: tty,
            host_pid: Some(77),
            host_bundle_id: None,
            host_window_id: None,
            host_terminal_id: None,
        }
    }

    fn jump(fake: &Fake, target: &TmuxTarget<'_>) -> JumpOutcome {
        jump_to_tmux_pane(target, "tmux", fake, fake)
    }

    #[test]
    fn confirms_after_switching_session_window_and_pane() {
        let fake = Fake::new(&["/dev/ttys001\t/dev/ttys001\t500\tattached,focused,UTF-8"]);
        assert_eq!(jump(&fake, &target(None)), JumpOutcome::Confirmed);
        let calls = fake.calls.borrow();
        assert!(calls.contains(&"tmux switch-client -c /dev/ttys001 -t $1".to_string()));
        assert!(calls.contains(&"tmux select-window -t @4".to_string()));
        assert!(calls.contains(&"tmux select-pane -t %7".to_string()));
    }

    #[test]
    fn passes_the_socket_path_to_every_tmux_call() {
        let fake = Fake::new(&["c\t/dev/ttys001\t500\tfocused"]);
        let target = TmuxTarget {
            socket_path: Some("/sock"),
            ..target(None)
        };
        assert_eq!(jump(&fake, &target), JumpOutcome::Confirmed);
        assert!(fake
            .calls
            .borrow()
            .iter()
            .filter(|c| c.starts_with("tmux"))
            .all(|c| c.starts_with("tmux -S /sock ")));
    }

    #[test]
    fn missing_pane_and_detached_session_are_unavailable() {
        let mut gone = Fake::new(&["c\t/dev/ttys001\t500\tfocused"]);
        gone.pane_exists = false;
        assert!(matches!(jump(&gone, &target(None)), JumpOutcome::Unavailable { .. }));
        let detached = Fake::new(&[]);
        assert!(matches!(
            jump(&detached, &target(None)),
            JumpOutcome::Unavailable { .. }
        ));
    }

    #[test]
    fn picks_the_client_by_tty_and_refuses_to_guess_between_several() {
        let two = ["a\t/dev/ttys001\t500\tfocused", "b\t/dev/ttys002\t501\tfocused"];
        let fake = Fake::new(&two);
        assert_eq!(jump(&fake, &target(Some("/dev/ttys002"))), JumpOutcome::Confirmed);
        assert!(fake
            .calls
            .borrow()
            .contains(&"tmux switch-client -c b -t $1".to_string()));

        let fake = Fake::new(&two);
        assert!(matches!(jump(&fake, &target(None)), JumpOutcome::Unconfirmed { .. }));
        assert!(
            !fake.calls.borrow().iter().any(|c| c.contains("switch-client")),
            "nothing is switched when the client is ambiguous"
        );
    }

    #[test]
    fn a_missing_original_tty_never_switches_the_remaining_client() {
        let fake = Fake::new(&["b\t/dev/ttys002\t501\tfocused"]);
        let outcome = jump(&fake, &target(Some("/dev/ttys001")));
        assert!(!fake.calls.borrow().iter().any(|c| c.contains("switch-client")));
        assert!(matches!(outcome, JumpOutcome::Unconfirmed { .. }));
    }

    #[test]
    fn without_a_tty_a_client_attached_elsewhere_is_not_a_candidate() {
        let mut fake = Fake::new(&["b\t/dev/ttys002\t501\tfocused"]);
        fake.attached_session = "$2";
        let outcome = jump(&fake, &target(None));
        assert!(!fake.calls.borrow().iter().any(|c| c.contains("switch-client")));
        assert!(matches!(outcome, JumpOutcome::Unavailable { .. }));
    }

    #[test]
    fn terminal_not_frontmost_is_unconfirmed() {
        let mut fake = Fake::new(&["c\t/dev/ttys001\t500\tfocused"]);
        fake.activates = false;
        assert!(matches!(jump(&fake, &target(None)), JumpOutcome::Unconfirmed { .. }));
    }

    #[test]
    fn another_tab_in_front_is_unconfirmed() {
        // The terminal app is frontmost but this client's tab has no focus.
        let fake = Fake::new(&["c\t/dev/ttys001\t500\tattached,UTF-8"]);
        assert!(matches!(jump(&fake, &target(None)), JumpOutcome::Unconfirmed { .. }));
    }

    #[test]
    fn client_showing_another_pane_is_unconfirmed() {
        let mut fake = Fake::new(&["c\t/dev/ttys001\t500\tfocused"]);
        fake.landed = "$1\t@4\t%9";
        assert!(matches!(jump(&fake, &target(None)), JumpOutcome::Unconfirmed { .. }));
    }

    #[test]
    fn finds_the_terminal_app_from_the_client_process_when_unbound() {
        let fake = Fake::new(&["c\t/dev/ttys001\t500\tfocused"]);
        let target = TmuxTarget {
            host_pid: None,
            ..target(None)
        };
        assert_eq!(jump(&fake, &target), JumpOutcome::Confirmed);
        assert_eq!(fake.frontmost.get(), Some(77));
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

    #[test]
    fn ghostty_bound_terminal_focus_confirms_even_with_focus_events_off() {
        let mut fake = Fake::new(&["c\t/dev/ttys001\t500\tattached,UTF-8"]);
        fake.focus_events = "off";
        fake.ghostty_focus_ok = true;
        let target = TmuxTarget {
            host_bundle_id: Some("com.mitchellh.ghostty"),
            host_window_id: Some("win-1"),
            host_terminal_id: Some("term-2"),
            ..target(None)
        };
        assert_eq!(jump(&fake, &target), JumpOutcome::Confirmed);
    }

    #[test]
    fn distinguishes_focus_events_off_from_other_tab_in_front() {
        let mut off = Fake::new(&["c\t/dev/ttys001\t500\tattached,UTF-8"]);
        off.focus_events = "off";
        match jump(&off, &target(None)) {
            JumpOutcome::Unconfirmed { reason } => assert!(reason.contains("focus-events is off")),
            other => panic!("unexpected {other:?}"),
        }

        let on = Fake::new(&["c\t/dev/ttys001\t500\tattached,UTF-8"]);
        match jump(&on, &target(None)) {
            JumpOutcome::Unconfirmed { reason } => assert!(reason.contains("another terminal tab")),
            other => panic!("unexpected {other:?}"),
        }
    }
}
