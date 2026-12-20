use std::collections::HashMap;
use std::ffi::c_void;
use std::process::Command;

use objc2_app_kit::NSRunningApplication;
use ohmyc_core::assistant::{JumpOutcome, SessionLocator};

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
        let host_pid = ghostty_with_terminal_tty()?;
        check_ghostty_access(host_pid, false).ok()?;
        let report = ghostty_terminals()?;
        Self::with_processes(host_pid, &report)
    }

    fn with_processes(host_pid: i32, report: &str) -> Option<Self> {
        let output = Command::new("/bin/ps")
            .args(["-axo", "pid=,ppid=,pgid=,tpgid=,tty="])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(Self::parse(host_pid, &String::from_utf8(output.stdout).ok()?, report))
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

    fn foreground_client(&self, client_pid: i32) -> Option<&Process> {
        let process = self.processes.get(&client_pid)?;
        (process.foreground > 0 && process.group == process.foreground && process.tty != "??" && self.owns(client_pid))
            .then_some(process)
    }

    fn locate(&self, client_pid: i32) -> Option<SessionLocator> {
        let process = self.foreground_client(client_pid)?;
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

    fn resolve_click(
        &self,
        client_pid: i32,
        authorize: impl FnOnce(i32) -> Result<(), &'static str>,
        refresh: impl FnOnce() -> Option<Self>,
    ) -> Result<SessionLocator, &'static str> {
        let before = self
            .foreground_client(client_pid)
            .ok_or("No active Claude session in Ghostty")?;
        authorize(self.host_pid)?;
        let current = refresh().ok_or("Could not read Ghostty terminals")?;
        if current.host_pid != self.host_pid
            || current
                .foreground_client(client_pid)
                .is_none_or(|p| p.tty != before.tty || p.group != before.group)
        {
            return Err("The Claude session changed while waiting for access");
        }
        current.locate(client_pid).ok_or("No verified Ghostty terminal")
    }
}

pub(in crate::assistant) fn binding_on_click(client_pid: i32) -> Result<SessionLocator, &'static str> {
    let host_pid = ghostty_with_terminal_tty().ok_or("Open Claude directly in Ghostty 1.4 or later")?;
    let before = Inventory::with_processes(host_pid, "").ok_or("Could not check the Claude process")?;
    before.resolve_click(client_pid, |pid| check_ghostty_access(pid, true), Inventory::read)
}

pub(in crate::assistant) fn bindings(clients: impl IntoIterator<Item = i32>) -> HashMap<i32, SessionLocator> {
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

pub(in crate::assistant) fn jump(locator: &SessionLocator, still_current: impl Fn() -> bool) -> JumpOutcome {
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
        || focus_ghostty_terminal(window_id, terminal_id),
        || {
            Inventory::read().is_some_and(|inventory| {
                same_surface(&inventory)
                    && inventory
                        .focused
                        .as_ref()
                        .is_some_and(|(window, terminal)| window == window_id && terminal == terminal_id)
                    && super::frontmost_pid() == Some(*host_pid)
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

// AEDataModel.h packs AEDesc on two-byte boundaries.
#[repr(C, packed(2))]
struct AppleEventAddress {
    descriptor_type: u32,
    data_handle: *mut c_void,
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AECreateDesc(kind: u32, data: *const c_void, size: isize, address: *mut AppleEventAddress) -> i16;
    fn AEDisposeDesc(address: *mut AppleEventAddress) -> i16;
    fn AEDeterminePermissionToAutomateTarget(
        address: *const AppleEventAddress,
        event_class: u32,
        event_id: u32,
        ask: u8,
    ) -> i32;
}

fn check_ghostty_access(pid: i32, ask: bool) -> Result<(), &'static str> {
    let mut address = AppleEventAddress {
        descriptor_type: 0,
        data_handle: std::ptr::null_mut(),
    };
    // SAFETY: kpid takes a native pid_t. An initialized descriptor is disposed exactly once.
    unsafe {
        if AECreateDesc(
            u32::from_be_bytes(*b"kpid"),
            (&pid as *const i32).cast(),
            4,
            &mut address,
        ) != 0
        {
            return Err("Could not check Ghostty automation access");
        }
        let wildcard = u32::from_be_bytes(*b"****");
        let status = AEDeterminePermissionToAutomateTarget(&address, wildcard, wildcard, u8::from(ask));
        AEDisposeDesc(&mut address);
        match status {
            0 => Ok(()),
            -1743 | -1744 => Err("Allow OhMyC to control Ghostty in System Settings → Privacy & Security → Automation"),
            _ => Err("Could not check Ghostty automation access"),
        }
    }
}

fn ghostty_with_terminal_tty() -> Option<i32> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&objc2_foundation::NSString::from_str(
        "com.mitchellh.ghostty",
    ))
    .to_vec();
    let [app] = apps.as_slice() else { return None };
    let pid = app.processIdentifier();
    let bundle = std::path::PathBuf::from(app.bundleURL()?.path()?.to_string());
    let dictionary = std::fs::read_to_string(bundle.join("Contents/Resources/Ghostty.sdef")).ok()?;
    (pid > 0 && dictionary.contains("code=\"Gtty\"") && dictionary.contains("code=\"Gpid\"")).then_some(pid)
}

// Ghostty defines a "tab" class. Use an explicit "\t" in both scripts.
const GHOSTTY_TERMINALS_SCRIPT: &str = r#"with timeout of 2 seconds
    tell application id "com.mitchellh.ghostty"
        set results to {linefeed}
        try
            set selectedTerminal to focused terminal of selected tab of front window
            set results to {(id of front window) & "\t" & (id of selectedTerminal) & linefeed}
        end try
        repeat with w in windows
            set windowID to id of w
            repeat with t in tabs of w
                repeat with term in terminals of t
                    set end of results to windowID & "\t" & (id of term) & "\t" & («class Gtty» of term) & "\t" & («class Gpid» of term as text) & linefeed
                end repeat
            end repeat
        end repeat
        return results as text
    end tell
end timeout"#;

fn ghostty_terminals() -> Option<String> {
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", GHOSTTY_TERMINALS_SCRIPT])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then_some(String::from_utf8(output.stdout).ok()?)
}

fn applescript_quote(raw: &str) -> String {
    let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn ghostty_focus_script(window_id: &str, terminal_id: &str) -> String {
    format!(
        r#"tell application id "com.mitchellh.ghostty"
    set targetWindow to first window whose id is {win}
    set found to missing value
    repeat with t in tabs of targetWindow
        repeat with term in terminals of t
            if id of term is {term} then
                set found to term
                exit repeat
            end if
        end repeat
        if found is not missing value then exit repeat
    end repeat
    if found is missing value then error "terminal not found"
    focus found
    return (id of front window) & "\t" & (id of focused terminal of selected tab of front window)
end tell"#,
        win = applescript_quote(window_id),
        term = applescript_quote(terminal_id),
    )
}

/// Focus a specific Ghostty window and terminal split via AppleScript,
/// returning true only when Ghostty reports both in its front window.
pub(in crate::assistant) fn focus_ghostty_terminal(window_id: &str, terminal_id: &str) -> bool {
    let script = ghostty_focus_script(window_id, terminal_id);
    let Ok(output) = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut parts = stdout.trim().split('\t');
    parts.next() == Some(window_id) && parts.next() == Some(terminal_id)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const PROCESSES: &str = "42 10 42 42 ttys014\n43 11 43 43 ttys015\n        10 1 10 0 ??\n11 10 11 0 ??\n        44 10 44 42 ttys014\n45 1 45 45 ttys014";
    const SURFACES: &str = "window\tleft\nwindow\tleft\t/dev/ttys014\t42\nwindow\tright\t/dev/ttys015\t43";

    #[test]
    fn a_click_can_bind_the_second_client_after_granting_access() {
        let before = Inventory::parse(10, PROCESSES, "");
        let refreshed = || Some(Inventory::parse(10, PROCESSES, SURFACES));
        assert!(before.locate(43).is_none());
        let target = before.resolve_click(43, |_| Ok(()), refreshed).unwrap();
        assert!(matches!(
            target,
            SessionLocator::GhosttyTerminal { client_pid: 43, terminal_id, .. } if terminal_id == "right"
        ));
        for pid in [44, 45, 99] {
            assert!(before
                .resolve_click(pid, |_| panic!("unrelated or inactive client"), refreshed)
                .is_err());
        }
        let denied = before.resolve_click(43, |_| Err("denied"), || panic!("read without permission"));
        assert_eq!(denied, Err("denied"));
    }

    #[test]
    fn a_click_rejects_a_client_that_moved_during_the_prompt() {
        let before = Inventory::parse(10, PROCESSES, "");
        let moved = Inventory::parse(10, "43 10 43 43 ttys016", "\nwindow\tother\t/dev/ttys016\t43");
        assert!(moved.locate(43).is_some());
        assert!(before.resolve_click(43, |_| Ok(()), || Some(moved)).is_err());
    }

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

    #[test]
    fn ghostty_reports_use_explicit_tabs_for_each_column_boundary() {
        let separators = |script: &str| script.matches(r#" & "\t" & "#).count();
        assert_eq!(separators(GHOSTTY_TERMINALS_SCRIPT), 4);
        assert_eq!(separators(&ghostty_focus_script("w", "right")), 1);
    }

    #[test]
    fn apple_event_address_matches_macos_sdk() {
        assert_eq!(std::mem::size_of::<AppleEventAddress>(), 12);
        assert_eq!(std::mem::align_of::<AppleEventAddress>(), 2);
        assert_eq!(std::mem::offset_of!(AppleEventAddress, data_handle), 4);
    }

    #[test]
    fn applescript_quote_escapes_backslashes_and_quotes() {
        assert_eq!(applescript_quote(r#"a"b\c"#), r#""a\"b\\c""#);
    }
}
