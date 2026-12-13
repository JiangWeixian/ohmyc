use std::collections::HashMap;
use std::process::Command;

use ohmyc_core::assistant::{JumpOutcome, SessionLocator};

use super::macos;

#[derive(Debug)]
struct Process {
    parent: i32,
    group: i32,
    foreground: i32,
    tty: String,
}

#[derive(Debug)]
struct Surface {
    window_id: String,
    terminal_id: String,
    tty: String,
    foreground: i32,
}

struct Inventory {
    host_pid: i32,
    processes: HashMap<i32, Process>,
    surfaces: Vec<Surface>,
    focused: Option<(String, String)>,
}

impl Inventory {
    fn read() -> Option<Self> {
        let host_pid = macos::ghostty_with_terminal_tty()?;
        let report = macos::ghostty_terminals()?;
        let output = Command::new("/bin/ps")
            .args(["-axo", "pid=,ppid=,pgid=,tpgid=,tty="])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(Self::parse(host_pid, &String::from_utf8(output.stdout).ok()?, &report))
    }

    fn parse(host_pid: i32, processes: &str, surfaces: &str) -> Self {
        let processes = processes
            .lines()
            .filter_map(|line| {
                let [pid, parent, group, foreground, tty] =
                    line.split_whitespace().collect::<Vec<_>>().try_into().ok()?;
                Some((
                    pid.parse().ok()?,
                    Process {
                        parent: parent.parse().ok()?,
                        group: group.parse().ok()?,
                        foreground: foreground.parse().ok()?,
                        tty: tty.strip_prefix("/dev/").unwrap_or(tty).to_owned(),
                    },
                ))
            })
            .collect();
        let mut lines = surfaces.lines();
        let focused = lines.next().and_then(|line| {
            let (window, terminal) = line.split_once('\t')?;
            (!window.is_empty() && !terminal.is_empty()).then(|| (window.to_owned(), terminal.to_owned()))
        });
        let surfaces = lines
            .filter_map(|line| {
                let [window_id, terminal_id, tty, foreground] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
                let tty = tty.strip_prefix("/dev/")?;
                if window_id.is_empty() || terminal_id.is_empty() || tty.is_empty() {
                    return None;
                }
                Some(Surface {
                    window_id: window_id.to_owned(),
                    terminal_id: terminal_id.to_owned(),
                    tty: tty.to_owned(),
                    foreground: foreground.parse().ok()?,
                })
            })
            .collect();
        Self {
            host_pid,
            processes,
            surfaces,
            focused,
        }
    }

    fn owns(&self, mut pid: i32) -> bool {
        for _ in 0..16 {
            if pid == self.host_pid {
                return true;
            }
            let Some(process) = self.processes.get(&pid) else {
                return false;
            };
            pid = process.parent;
        }
        false
    }

    fn locate(&self, client_pid: i32) -> Option<SessionLocator> {
        let process = self.processes.get(&client_pid)?;
        if process.foreground <= 0 || process.group != process.foreground || !self.owns(client_pid) {
            return None;
        }
        let mut matches = self.surfaces.iter().filter(|surface| surface.tty == process.tty);
        let surface = matches.next()?;
        if matches.next().is_some() || surface.foreground != process.foreground {
            return None;
        }
        Some(SessionLocator::GhosttyTerminal {
            host_pid: self.host_pid,
            client_pid,
            tty: surface.tty.clone(),
            window_id: surface.window_id.clone(),
            terminal_id: surface.terminal_id.clone(),
        })
    }
}

pub(super) fn bindings(clients: impl IntoIterator<Item = i32>) -> HashMap<i32, SessionLocator> {
    let mut clients = clients.into_iter().peekable();
    if clients.peek().is_none() {
        return HashMap::new();
    }
    let Some(inventory) = Inventory::read() else {
        return HashMap::new();
    };
    clients
        .filter_map(|pid| inventory.locate(pid).map(|locator| (pid, locator)))
        .collect()
}

pub(super) fn jump(locator: &SessionLocator, still_current: impl Fn() -> bool) -> JumpOutcome {
    let SessionLocator::GhosttyTerminal {
        host_pid,
        client_pid,
        window_id,
        terminal_id,
        ..
    } = locator
    else {
        return JumpOutcome::Unavailable {
            reason: "No verified Ghostty terminal".into(),
        };
    };
    let same_surface =
        |inventory: &Inventory| still_current() && inventory.locate(*client_pid).as_ref() == Some(locator);
    confirm(
        || Inventory::read().is_some_and(|inventory| same_surface(&inventory)),
        || macos::focus_ghostty_terminal(window_id, terminal_id),
        || {
            Inventory::read().is_some_and(|inventory| {
                same_surface(&inventory)
                    && inventory
                        .focused
                        .as_ref()
                        .is_some_and(|(window, terminal)| window == window_id && terminal == terminal_id)
                    && macos::frontmost_pid() == Some(*host_pid)
            })
        },
    )
}

fn confirm(
    still_bound: impl FnOnce() -> bool,
    focus: impl FnOnce() -> bool,
    landed: impl FnOnce() -> bool,
) -> JumpOutcome {
    if still_bound() && focus() && landed() {
        JumpOutcome::Confirmed
    } else {
        JumpOutcome::Unconfirmed {
            reason: "Could not confirm the Claude session in Ghostty".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const PROCESSES: &str = "42 10 42 42 ttys014\n43 11 43 43 ttys015\n        10 1 10 0 ??\n11 10 11 0 ??\n        44 10 44 42 ttys014\n45 1 45 45 ttys014";
    const SURFACES: &str = "window\tleft\nwindow\tleft\t/dev/ttys014\t42\nwindow\tright\t/dev/ttys015\t43";

    #[test]
    fn binds_each_foreground_client_to_its_own_surface_in_a_shared_window() {
        let inventory = Inventory::parse(10, PROCESSES, SURFACES);
        for (pid, expected) in [(42, "left"), (43, "right")] {
            let Some(SessionLocator::GhosttyTerminal { terminal_id, .. }) = inventory.locate(pid) else {
                panic!("no surface for {pid}");
            };
            assert_eq!(terminal_id, expected);
        }
        assert!(inventory.locate(44).is_none(), "background client");
        assert!(inventory.locate(45).is_none(), "unrelated process");
    }

    #[test]
    fn refuses_missing_ambiguous_and_stale_tty_evidence() {
        for surface in [
            "\nwindow\tleft",
            "\nwindow\tleft\t/dev/ttys014\t43",
            "\nwindow\tleft\t/dev/ttys014\t42\nother\tright\t/dev/ttys014\t43",
        ] {
            assert!(Inventory::parse(10, PROCESSES, surface).locate(42).is_none());
        }
    }

    #[test]
    fn requires_the_same_surface_before_and_after_focus_and_the_right_app_in_front() {
        let called = Cell::new(false);
        let mark_focus = || {
            called.set(true);
            true
        };
        assert!(matches!(
            confirm(|| false, mark_focus, || true),
            JumpOutcome::Unconfirmed { .. }
        ));
        assert!(!called.get());
        assert!(matches!(
            confirm(|| !called.get(), mark_focus, || !called.get()),
            JumpOutcome::Unconfirmed { .. }
        ));
        assert!(matches!(
            confirm(|| true, || false, || true),
            JumpOutcome::Unconfirmed { .. }
        ));
        assert!(matches!(
            confirm(|| true, || true, || false),
            JumpOutcome::Unconfirmed { .. }
        ));
        assert!(matches!(confirm(|| true, || true, || true), JumpOutcome::Confirmed));
    }
}
