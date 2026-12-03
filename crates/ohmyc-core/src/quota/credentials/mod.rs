//! Read-only credential resolution for the quota providers.
//!
//! Hard rules:
//! - **Never refresh or write back tokens.** Grok and Kimi rotate refresh
//!   tokens on use; touching them would log the user out of their own CLI.
//!   An expired token surfaces as `CredentialOutcome::Expired`, which becomes
//!   `SnapshotStatus::TokenExpired` ("open the official CLI once to recover").
//! - Credentials are read → used → discarded. They are never written to disk,
//!   never logged, and never embedded in error messages.

mod antigravity;
mod cchost;
mod claude;
mod codex;
mod cursor;
mod gemini;
mod glm;
mod grok;
mod kimi;
mod opencode_go;

#[cfg(test)]
mod test_support;

pub use antigravity::{antigravity_cli, run_antigravity_cli};
pub use cchost::{cchost, CchostCredential};
pub use claude::{claude, claude_home};
#[allow(unused_imports)]
pub use codex::{codex, codex_home, CodexOutcome, CodexTokens};
pub use cursor::cursor;
pub use gemini::gemini;
#[allow(unused_imports)]
pub use glm::{glm, GlmCredential, GlmOutcome, GlmRegion};
pub use grok::grok;
pub use kimi::kimi;
#[allow(unused_imports)]
pub use opencode_go::{opencode_go, OpenCodeGoCredential, OpenCodeGoOutcome};

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde_json::Value;

/// Outcome of resolving one provider's locally stored credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialOutcome {
    Token(String),
    NotLoggedIn,
    Expired,
}

#[cfg(all(target_os = "macos", not(test)))]
pub(super) const KEYCHAIN_TIMEOUT: Duration = Duration::from_secs(3);
pub(super) const AGENT_STATUS_TIMEOUT: Duration = Duration::from_secs(10);
/// Grok/Kimi tokens are short-lived; treat them as expired this early so we
/// never hand out a token that dies mid-request.
pub(super) const EARLY_EXPIRY_MARGIN_SECONDS: i64 = 60;

pub(super) fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
}

pub(super) fn home_join(rel: &str) -> Option<PathBuf> {
    Some(dirs::home_dir()?.join(rel))
}

pub(super) fn read_json(path: &PathBuf) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub(super) fn non_empty_str(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

pub(super) fn env_string(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .and_then(|value| non_empty_str(Some(&Value::String(value))))
}

/// `now + margin >= expires` → treat as expired.
pub(super) fn epoch_expired(expires_epoch_seconds: f64, margin_seconds: i64) -> bool {
    let now = Utc::now().timestamp() as f64;
    now + margin_seconds as f64 >= expires_epoch_seconds
}

/// Epoch milliseconds → expiry check with zero margin.
pub(super) fn epoch_millis_expired(expires_epoch_millis: f64) -> bool {
    epoch_expired(expires_epoch_millis / 1000.0, 0)
}

/// Parse an expiry value that may be an RFC3339 string, a numeric string, or
/// a JSON number in epoch seconds (values ≥ 1e12 are treated as millis).
pub(super) fn flexible_expiry_epoch_seconds(value: &Value) -> Option<f64> {
    match value {
        Value::String(s) => {
            let s = s.trim();
            if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
                return Some(dt.timestamp() as f64);
            }
            s.parse::<f64>().ok().map(normalize_epoch_seconds)
        }
        Value::Number(n) => n.as_f64().map(normalize_epoch_seconds),
        _ => None,
    }
}

fn normalize_epoch_seconds(v: f64) -> f64 {
    if v >= 1e12 {
        v / 1000.0
    } else {
        v
    }
}

/// Run a command with a hard timeout. Unix children get their own process
/// group so timeout also reaches descendants. Stdout drains on a reader
/// thread, but receiving the result is bounded even if a detached descendant
/// keeps the pipe open. Stored output truncates at 64 KiB.
pub(super) fn run_with_timeout(mut command: Command, timeout: Duration) -> Option<Output> {
    const MAX_STDOUT: usize = 64 * 1024;
    const READ_RESULT_TIMEOUT: Duration = Duration::from_millis(100);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command.stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let mut pipe = child.stdout.take()?;
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::io::Read as _;
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let room = MAX_STDOUT.saturating_sub(kept.len());
                    if room > 0 {
                        kept.extend_from_slice(&buf[..n.min(room)]);
                    }
                }
            }
        }
        let _ = sender.send(kept);
    });
    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            _ => {
                kill_process_group(&mut child);
                let _ = child.wait();
                let _ = receiver.recv_timeout(READ_RESULT_TIMEOUT);
                return None;
            }
        }
    };
    let stdout = receiver.recv_timeout(READ_RESULT_TIMEOUT).unwrap_or_default();
    Some(Output {
        status,
        stdout,
        stderr: Vec::new(),
    })
}

#[cfg(unix)]
fn kill_process_group(child: &mut std::process::Child) {
    let group = child.id().to_string();
    let _ = Command::new("/bin/kill")
        .args(["-TERM", "--", &format!("-{group}")])
        .status();
    let _ = child.kill();
}

#[cfg(not(unix))]
fn kill_process_group(child: &mut std::process::Child) {
    let _ = child.kill();
}

pub(super) fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
            #[cfg(windows)]
            {
                let exe = dir.join(format!("{name}.exe"));
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn run_with_timeout_captures_stdout() {
        let mut command = Command::new("/bin/echo");
        command.arg("hello");
        let output = run_with_timeout(command, Duration::from_secs(5)).unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "hello");
    }

    #[cfg(unix)]
    #[test]
    fn run_with_timeout_kills_overrun_children() {
        let mut command = Command::new("/bin/sleep");
        command.arg("30");
        let started = std::time::Instant::now();
        assert!(run_with_timeout(command, Duration::from_millis(100)).is_none());
        // The kill is prompt — nowhere near the child's own 30s runtime.
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn run_with_timeout_caps_stdout_at_64kib() {
        let mut command = Command::new("/usr/bin/head");
        command.args(["-c", "100000", "/dev/zero"]);
        let output = run_with_timeout(command, Duration::from_secs(5)).unwrap();
        assert_eq!(output.stdout.len(), 64 * 1024);
    }

    #[test]
    fn flexible_expiry_accepts_rfc3339_and_epochs() {
        assert_eq!(
            flexible_expiry_epoch_seconds(&Value::String("2026-10-01T00:00:00Z".into())),
            Some(
                DateTime::parse_from_rfc3339("2026-10-01T00:00:00Z")
                    .unwrap()
                    .timestamp() as f64
            )
        );
        assert_eq!(
            flexible_expiry_epoch_seconds(&serde_json::json!(1_780_000_000)),
            Some(1_780_000_000.0)
        );
        assert_eq!(
            flexible_expiry_epoch_seconds(&serde_json::json!(1_780_000_000_000_i64)),
            Some(1_780_000_000.0)
        );
        assert_eq!(flexible_expiry_epoch_seconds(&Value::Null), None);
    }

    #[cfg(unix)]
    #[test]
    fn run_with_timeout_kills_the_process_group_without_waiting_for_pipe_descendants() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "sleep 3 & exec sleep 3"]);
        let started = std::time::Instant::now();
        assert!(run_with_timeout(command, Duration::from_millis(100)).is_none());
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
