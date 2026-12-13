//! Opening a Codex Desktop thread and proving it is the one on screen.
//!
//! Codex accepts `codex://threads/<id>` but returns nothing. The only
//! thread-specific evidence is its own log: each time a window's route
//! changes it writes a line with `ownerRoutePath=/local/<id> windowId=N`.
//! That format is undocumented, so anything unexpected is `Unconfirmed`,
//! never a guess.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use ohmyc_core::assistant::{is_codex_thread_id, JumpOutcome};

use super::jump::{Desktop, Runner};

pub const CODEX_BUNDLE_ID: &str = "com.openai.codex";
const POLL_MS: u64 = 100;
const POLLS: u32 = 25;
/// Cap on log bytes read per poll; route lines are a few hundred bytes.
const MAX_READ: u64 = 4 << 20;

/// True when the newest route any Codex window reported in `log` is the
/// target thread. A later move to another route in that window cancels it.
pub fn landed_on_thread(log: &str, thread_id: &str) -> bool {
    let target = format!("/local/{thread_id}");
    let mut last_route_by_window: HashMap<&str, &str> = HashMap::new();
    for line in log.lines() {
        let Some(route) = field(line, "ownerRoutePath=") else {
            continue;
        };
        let Some(window) = field(line, "windowId=") else {
            continue;
        };
        last_route_by_window.insert(window, route);
    }
    last_route_by_window.values().any(|route| *route == target)
}

fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let start = line.find(name)? + name.len();
    let value = line[start..].split_whitespace().next()?;
    (!value.is_empty()).then_some(value)
}

/// Codex writes one directory of logs per UTC day; the two newest cover a
/// click around midnight.
fn log_files(root: &Path) -> Vec<PathBuf> {
    fn newest(dir: &Path, take: usize) -> Vec<PathBuf> {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        entries.sort();
        entries.into_iter().rev().take(take).collect()
    }
    let mut days = Vec::new();
    for year in newest(root, 1) {
        for month in newest(&year, 2) {
            days.extend(newest(&month, 2));
        }
    }
    days.sort();
    days.iter()
        .rev()
        .take(2)
        .flat_map(|day| newest(day, usize::MAX))
        .filter(|path| path.extension().is_some_and(|ext| ext == "log"))
        .collect()
}

/// Where every log ended before the click, so only later lines count.
pub struct LogMark {
    root: PathBuf,
    sizes: HashMap<PathBuf, u64>,
}

impl LogMark {
    pub fn take(root: &Path) -> Self {
        let sizes = log_files(root)
            .into_iter()
            .filter_map(|path| Some((std::fs::metadata(&path).ok()?.len(), path)))
            .map(|(len, path)| (path, len))
            .collect();
        Self {
            root: root.to_path_buf(),
            sizes,
        }
    }

    /// Everything written since the mark, across existing and new log files.
    pub fn written_since(&self) -> String {
        let mut text = String::new();
        for path in log_files(&self.root) {
            let from = self.sizes.get(&path).copied().unwrap_or(0);
            let Ok(mut file) = std::fs::File::open(&path) else {
                continue;
            };
            if file.seek(SeekFrom::Start(from)).is_err() {
                continue;
            }
            let mut bytes = Vec::new();
            if file.take(MAX_READ).read_to_end(&mut bytes).is_ok() {
                text.push_str(&String::from_utf8_lossy(&bytes));
                text.push('\n');
            }
        }
        text
    }
}

/// What the Codex jump needs from the system beyond `Runner`/`Desktop`.
pub trait CodexHost {
    fn frontmost_bundle_id(&self) -> Option<String>;
}

pub fn jump_to_codex_thread<R: Runner, D: Desktop + CodexHost>(
    thread_id: &str,
    log_root: &Path,
    runner: &R,
    desktop: &D,
) -> JumpOutcome {
    if !is_codex_thread_id(thread_id) {
        return JumpOutcome::Unavailable {
            reason: "This Codex session has no thread to open".to_string(),
        };
    }
    let mark = LogMark::take(log_root);
    let url = format!("codex://threads/{thread_id}");
    if runner.run("/usr/bin/open", &[&url]).is_none() {
        return JumpOutcome::Failed {
            reason: "Codex could not be opened".to_string(),
        };
    }
    for _ in 0..POLLS {
        desktop.wait_ms(POLL_MS);
        let in_front = desktop.frontmost_bundle_id().as_deref() == Some(CODEX_BUNDLE_ID);
        if in_front && landed_on_thread(&mark.written_since(), thread_id) {
            return JumpOutcome::Confirmed;
        }
    }
    JumpOutcome::Unconfirmed {
        reason: "Opened in Codex, but it did not confirm landing on this thread".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::Write;

    use super::*;

    const A: &str = "01a2323a-c5da-71c3-adce-b6ad3925de5c";
    const B: &str = "01a0ebcb-2c54-7e20-8f6c-69388f6da9de";

    fn route(thread: &str, window: u32) -> String {
        format!(
            "2026-12-12T13:19:06.600Z info [electron-message-handler] IAB_LIFECYCLE received browser sidebar owner sync browserTabId=null conversationId={thread} originWebContentsId=1 ownerRoutePath=/local/{thread} windowId={window}\n"
        )
    }

    #[test]
    fn only_the_newest_route_of_a_window_counts() {
        assert!(landed_on_thread(&route(A, 1), A));
        assert!(!landed_on_thread(&route(B, 1), A));
        assert!(
            !landed_on_thread(&format!("{}{}", route(A, 1), route(B, 1)), A),
            "moved away again"
        );
        assert!(landed_on_thread(&format!("{}{}", route(B, 1), route(A, 1)), A));
        assert!(
            landed_on_thread(&format!("{}{}", route(A, 2), route(B, 1)), A),
            "another window still shows it"
        );
        let generic = "info name=thread_navigation outcome=success rendererWindowFocused=true rendererWindowId=1\n";
        assert!(
            !landed_on_thread(generic, A),
            "navigation success without a thread id proves nothing"
        );
        assert!(!landed_on_thread("ownerRoutePath=/settings/account windowId=1\n", A));
        assert!(!landed_on_thread("", A));
    }

    struct Fake {
        log: PathBuf,
        /// Written to the log when `open` runs, as Codex would.
        on_open: String,
        frontmost: Option<&'static str>,
        opened: RefCell<Vec<String>>,
    }

    impl Runner for Fake {
        fn run(&self, _program: &str, args: &[&str]) -> Option<String> {
            self.opened.borrow_mut().push(args.join(" "));
            let mut file = std::fs::OpenOptions::new().append(true).open(&self.log).unwrap();
            file.write_all(self.on_open.as_bytes()).unwrap();
            Some(String::new())
        }
    }

    impl Desktop for Fake {
        fn activate(&self, _pid: i32) -> bool {
            true
        }
        fn frontmost_pid(&self) -> Option<i32> {
            None
        }
        fn wait_ms(&self, _ms: u64) {}
    }

    impl CodexHost for Fake {
        fn frontmost_bundle_id(&self) -> Option<String> {
            self.frontmost.map(str::to_string)
        }
    }

    fn fake(before: &str, on_open: &str, frontmost: Option<&'static str>) -> (tempfile::TempDir, Fake) {
        let dir = tempfile::tempdir().unwrap();
        let day = dir.path().join("2026/12/12");
        std::fs::create_dir_all(&day).unwrap();
        let log = day.join("codex-desktop-x-1117-t0-i1-000012-0.log");
        std::fs::write(&log, before).unwrap();
        let fake = Fake {
            log,
            on_open: on_open.to_string(),
            frontmost,
            opened: RefCell::new(Vec::new()),
        };
        (dir, fake)
    }

    fn jump(dir: &tempfile::TempDir, fake: &Fake, thread: &str) -> JumpOutcome {
        jump_to_codex_thread(thread, dir.path(), fake, fake)
    }

    #[test]
    fn confirms_when_codex_is_in_front_and_reports_the_thread_after_the_click() {
        let (dir, fake) = fake(&route(B, 1), &route(A, 1), Some(CODEX_BUNDLE_ID));
        assert_eq!(jump(&dir, &fake, A), JumpOutcome::Confirmed);
        assert_eq!(fake.opened.borrow().as_slice(), [format!("codex://threads/{A}")]);
    }

    #[test]
    fn evidence_from_before_the_click_does_not_count() {
        // The thread was already selected: Codex logs no new route.
        let (dir, fake) = fake(&route(A, 1), "", Some(CODEX_BUNDLE_ID));
        assert!(matches!(jump(&dir, &fake, A), JumpOutcome::Unconfirmed { .. }));
    }

    #[test]
    fn landing_elsewhere_or_staying_in_the_background_is_unconfirmed() {
        let (dir, other_thread) = fake("", &route(B, 1), Some(CODEX_BUNDLE_ID));
        assert!(matches!(jump(&dir, &other_thread, A), JumpOutcome::Unconfirmed { .. }));
        let (dir, behind) = fake("", &route(A, 1), Some("com.mitchellh.ghostty"));
        assert!(matches!(jump(&dir, &behind, A), JumpOutcome::Unconfirmed { .. }));
    }

    #[test]
    fn a_non_thread_id_is_never_passed_to_open() {
        let (dir, fake) = fake("", "", Some(CODEX_BUNDLE_ID));
        assert!(matches!(jump(&dir, &fake, "ses_abc"), JumpOutcome::Unavailable { .. }));
        assert!(fake.opened.borrow().is_empty());
    }
}
