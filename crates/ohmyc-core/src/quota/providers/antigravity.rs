//! Antigravity quota through the official `agy` JSON usage report.
//!
//! No OAuth files, internal HTTP endpoints, TUI scraping, or model prompts.
//! Every result is coalesced for 15 minutes to avoid passive high-frequency
//! refreshes. The provider remains opt-in through application settings.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::quota::credentials;
use crate::quota::types::{Provenance, QuotaProvider, SnapshotStatus, UsageSnapshot, UsageWindow, WindowKind};

const MIN_VERSION: (u64, u64, u64) = (1, 1, 11);
const CACHE_SECONDS: u64 = 900;
const SESSION_SECONDS: u64 = 18_000;
const WEEKLY_SECONDS: u64 = 604_800;

#[derive(Debug, Clone)]
struct CachedSnapshot {
    executable: String,
    fetched: Instant,
    snapshot: UsageSnapshot,
}

static CACHE: OnceLock<Mutex<Option<CachedSnapshot>>> = OnceLock::new();

fn cache() -> &'static Mutex<Option<CachedSnapshot>> {
    CACHE.get_or_init(|| Mutex::new(None))
}

#[derive(Debug, Default)]
pub struct AntigravityQuota;

impl AntigravityQuota {
    pub fn new() -> Self {
        Self
    }

    pub fn fetch(&self) -> UsageSnapshot {
        let Some(executable) = credentials::antigravity_cli() else {
            return with_status(SnapshotStatus::NotLoggedIn);
        };
        let key = executable.to_string_lossy().into_owned();
        {
            let cache = cache().lock().unwrap_or_else(|error| error.into_inner());
            if let Some(cached) = cache.as_ref() {
                if cached.executable == key && cached.fetched.elapsed() < Duration::from_secs(CACHE_SECONDS) {
                    return cached.snapshot.clone();
                }
            }
        }
        let snapshot = fetch_uncached(&executable);
        let mut cache = cache().lock().unwrap_or_else(|error| error.into_inner());
        *cache = Some(CachedSnapshot {
            executable: key,
            fetched: Instant::now(),
            snapshot: snapshot.clone(),
        });
        snapshot
    }
}

fn with_status(status: SnapshotStatus) -> UsageSnapshot {
    let mut snapshot = UsageSnapshot::with_status(QuotaProvider::Antigravity, status);
    snapshot.provenance = Provenance::OfficialEndpoint;
    snapshot
}

fn fetch_uncached(executable: &std::path::Path) -> UsageSnapshot {
    let Some(version) = credentials::run_antigravity_cli(executable, &["--version"], Duration::from_secs(3)) else {
        return with_status(SnapshotStatus::Error {
            message: "could not run agy --version".to_string(),
        });
    };
    if !version.status.success() {
        return with_status(SnapshotStatus::Error {
            message: "agy --version failed".to_string(),
        });
    }
    let version_text = String::from_utf8_lossy(&version.stdout);
    let Some(version_number) = parse_version(&version_text) else {
        return with_status(SnapshotStatus::Unsupported {
            message: Some("agy 1.1.11 or later is required for JSON usage reports".to_string()),
        });
    };
    if version_number < MIN_VERSION {
        return with_status(SnapshotStatus::Unsupported {
            message: Some("agy 1.1.11 or later is required for JSON usage reports".to_string()),
        });
    }

    let Some(output) = credentials::run_antigravity_cli(
        executable,
        &["-p", "/usage", "--output-format", "json"],
        Duration::from_secs(90),
    ) else {
        return with_status(SnapshotStatus::Error {
            message: "agy usage report timed out".to_string(),
        });
    };
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
        if ["sign in", "signin", "login", "unauthorized", "authentication"]
            .iter()
            .any(|needle| text.contains(needle))
        {
            return with_status(SnapshotStatus::NotLoggedIn);
        }
        return with_status(SnapshotStatus::Error {
            message: "agy usage report failed".to_string(),
        });
    }
    match parse_response(&String::from_utf8_lossy(&output.stdout)) {
        Ok(snapshot) => snapshot,
        Err(message) => with_status(SnapshotStatus::Error { message }),
    }
}

fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    text.split_whitespace().find_map(|part| {
        let mut numbers = part.trim_start_matches('v').split('.');
        let major = numbers.next()?.parse().ok()?;
        let minor = numbers.next()?.parse().ok()?;
        let patch = numbers.next()?.parse().ok()?;
        Some((major, minor, patch))
    })
}

#[derive(Debug, Deserialize)]
struct ReportEnvelope {
    command: Option<ReportCommand>,
}

#[derive(Debug, Deserialize)]
struct ReportCommand {
    data: Option<ReportData>,
}

#[derive(Debug, Deserialize)]
struct ReportData {
    groups: Option<Vec<ReportGroup>>,
}

#[derive(Debug, Deserialize)]
struct ReportGroup {
    #[serde(rename = "displayName", alias = "display_name", alias = "name")]
    display_name: Option<String>,
    buckets: Option<Vec<ReportBucket>>,
}

#[derive(Debug, Deserialize)]
struct ReportBucket {
    id: Option<String>,
    window: Option<String>,
    #[serde(rename = "remainingFraction", alias = "remaining_fraction")]
    remaining_fraction: Option<f64>,
    #[serde(rename = "resetTime", alias = "reset_time")]
    reset_time: Option<Value>,
}

fn family(group: &ReportGroup) -> Option<&'static str> {
    let name = group.display_name.as_deref()?.to_ascii_lowercase();
    if name.contains("gemini") {
        Some("Gemini")
    } else if name.contains("claude") || name.contains("gpt") {
        Some("Claude+GPT")
    } else {
        None
    }
}

fn window_shape(bucket: &ReportBucket) -> Option<(WindowKind, &'static str, u64)> {
    let cadence = bucket
        .window
        .as_deref()
        .or(bucket.id.as_deref())
        .unwrap_or("")
        .to_ascii_lowercase();
    if cadence.contains("5h") || cadence.contains("session") {
        Some((WindowKind::Session, "5h", SESSION_SECONDS))
    } else if cadence.contains("week") || cadence.contains("7d") {
        Some((WindowKind::Weekly, "Weekly", WEEKLY_SECONDS))
    } else {
        None
    }
}

fn parse_reset(value: Option<Value>) -> Option<DateTime<Utc>> {
    match value? {
        Value::String(text) => {
            if let Some(parsed) = super::parse_rfc3339(Some(&text)) {
                return Some(parsed);
            }
            parse_epoch(text.parse::<f64>().ok()?)
        }
        Value::Number(number) => parse_epoch(number.as_f64()?),
        _ => None,
    }
}

fn parse_epoch(value: f64) -> Option<DateTime<Utc>> {
    let seconds = if value >= 1e12 { value / 1000.0 } else { value };
    DateTime::from_timestamp(seconds.trunc() as i64, 0)
}

pub(crate) fn parse_response(body: &str) -> Result<UsageSnapshot, String> {
    let response: ReportEnvelope =
        serde_json::from_str(body).map_err(|error| format!("failed to parse agy usage response: {error}"))?;
    let groups = response
        .command
        .and_then(|command| command.data)
        .and_then(|data| data.groups);
    let mut windows = Vec::new();
    for group in groups.unwrap_or_default() {
        let Some(model) = family(&group) else {
            continue;
        };
        for bucket in group.buckets.unwrap_or_default() {
            let Some((kind, label, seconds)) = window_shape(&bucket) else {
                continue;
            };
            windows.push(UsageWindow {
                kind,
                label: label.to_string(),
                used_percent: bucket
                    .remaining_fraction
                    .map(|remaining| ((1.0 - remaining).clamp(0.0, 1.0)) * 100.0),
                resets_at: parse_reset(bucket.reset_time),
                window_seconds: Some(seconds),
                model: Some(model.to_string()),
            });
        }
    }
    if windows.is_empty() || windows.iter().all(|window| window.used_percent.is_none()) {
        return Ok(with_status(SnapshotStatus::Unsupported {
            message: Some("agy returned no measured quota buckets".to_string()),
        }));
    }
    let mut snapshot = UsageSnapshot::ok(QuotaProvider::Antigravity, windows, Vec::new(), None);
    snapshot.provenance = Provenance::OfficialEndpoint;
    Ok(snapshot)
}

#[cfg(test)]
fn clear_cache_for_tests() {
    let mut cache = cache().lock().unwrap_or_else(|error| error.into_inner());
    *cache = None;
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};
    use crate::quota::types::{Provenance, QuotaProvider, SnapshotStatus, WindowKind};
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    const FIXTURE: &str = include_str!("../fixtures/antigravity_usage.json");

    fn fake_cli(dir: &Path, version: &str) -> PathBuf {
        let path = dir.join("agy");
        let fixture = dir.join("usage.json");
        std::fs::write(&fixture, FIXTURE).unwrap();
        std::fs::write(
            &path,
            format!(
                r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  printf 'agy {version}\n'
  exit 0
fi
printf 'usage\n' >> "{log}"
printf '%s\n' "$@" >> "{log}"
printf 'AGY_CLI_DISABLE_AUTO_UPDATE=%s\n' "$AGY_CLI_DISABLE_AUTO_UPDATE" >> "{log}"
printf 'BROWSER=%s\n' "$BROWSER" >> "{log}"
printf 'PWD=%s\n' "$PWD" >> "{log}"
cat "{fixture}"
"#,
                version = version,
                log = dir.join("calls.log").display(),
                fixture = fixture.display(),
            ),
        )
        .unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        path
    }

    #[test]
    fn fixture_maps_both_families_and_reset_times() {
        let snapshot = parse_response(FIXTURE).unwrap();
        assert_eq!(snapshot.provider, QuotaProvider::Antigravity);
        assert_eq!(snapshot.provenance, Provenance::OfficialEndpoint);
        assert_eq!(snapshot.windows.len(), 4);
        let gemini_session = snapshot
            .windows
            .iter()
            .find(|window| window.model.as_deref() == Some("Gemini") && window.kind == WindowKind::Session)
            .unwrap();
        assert_eq!(gemini_session.used_percent, Some(37.5));
        assert_eq!(gemini_session.window_seconds, Some(18_000));
        assert!(gemini_session.resets_at.is_some());
        let claude_weekly = snapshot
            .windows
            .iter()
            .find(|window| window.model.as_deref() == Some("Claude+GPT") && window.kind == WindowKind::Weekly)
            .unwrap();
        assert_eq!(claude_weekly.used_percent, Some(50.0));
        assert_eq!(claude_weekly.window_seconds, Some(604_800));
    }

    #[test]
    fn snake_case_payload_and_missing_fraction_are_handled() {
        let snapshot = parse_response(
            r#"{"command":{"data":{"groups":[{"display_name":"Gemini Models","buckets":[
                {"id":"gemini-weekly","window":"weekly","remaining_fraction":0.25,"reset_time":"2026-12-05T00:00:00Z"},
                {"id":"gemini-5h","window":"5h","remaining_fraction":null,"reset_time":null}
            ]}]}}}"#,
        )
        .unwrap();
        assert_eq!(snapshot.windows.len(), 2);
        let weekly = snapshot
            .windows
            .iter()
            .find(|window| window.kind == WindowKind::Weekly)
            .unwrap();
        assert_eq!(weekly.used_percent, Some(75.0));
        let session = snapshot
            .windows
            .iter()
            .find(|window| window.kind == WindowKind::Session)
            .unwrap();
        assert_eq!(session.used_percent, None);
    }

    #[test]
    fn old_version_never_invokes_usage() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_cache_for_tests();
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_cli(dir.path(), "1.1.10");
        let _path = EnvGuard::set("ANTIGRAVITY_CLI_PATH", cli.to_str().unwrap());
        let snapshot = AntigravityQuota::new().fetch();
        assert!(matches!(snapshot.status, SnapshotStatus::Unsupported { .. }));
        assert!(!dir.path().join("calls.log").exists());
    }

    #[test]
    fn invalid_explicit_path_is_not_logged_in() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_cache_for_tests();
        let _path = EnvGuard::set("ANTIGRAVITY_CLI_PATH", "/nonexistent/agy");
        assert!(matches!(
            AntigravityQuota::new().fetch().status,
            SnapshotStatus::NotLoggedIn
        ));
    }

    #[test]
    fn fetch_uses_safe_arguments_and_coalesces_for_fifteen_minutes() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_cache_for_tests();
        let dir = tempfile::tempdir().unwrap();
        let cli = fake_cli(dir.path(), "1.2.2");
        let _path = EnvGuard::set("ANTIGRAVITY_CLI_PATH", cli.to_str().unwrap());
        let first = AntigravityQuota::new().fetch();
        let second = AntigravityQuota::new().fetch();
        assert!(matches!(first.status, SnapshotStatus::Ok));
        assert_eq!(first.fetched_at, second.fetched_at);
        let calls = std::fs::read_to_string(dir.path().join("calls.log")).unwrap();
        assert_eq!(calls.lines().filter(|line| *line == "usage").count(), 1);
        assert!(calls.contains("-p\n/usage\n--output-format\njson"));
        assert!(calls.contains("AGY_CLI_DISABLE_AUTO_UPDATE=true"));
        assert!(calls.contains("BROWSER=ohmyc-disabled-browser"));
        assert!(!calls.contains(&format!("PWD={}", env!("CARGO_MANIFEST_DIR"))));
    }

    #[test]
    fn changing_executable_path_invalidates_cache() {
        let _lock = ENV_LOCK.lock().unwrap();
        clear_cache_for_tests();
        let first_dir = tempfile::tempdir().unwrap();
        let second_dir = tempfile::tempdir().unwrap();
        let first = fake_cli(first_dir.path(), "1.2.2");
        let second = fake_cli(second_dir.path(), "1.2.2");
        {
            let _path = EnvGuard::set("ANTIGRAVITY_CLI_PATH", first.to_str().unwrap());
            assert!(matches!(AntigravityQuota::new().fetch().status, SnapshotStatus::Ok));
        }
        {
            let _path = EnvGuard::set("ANTIGRAVITY_CLI_PATH", second.to_str().unwrap());
            assert!(matches!(AntigravityQuota::new().fetch().status, SnapshotStatus::Ok));
        }
        assert!(first_dir.path().join("calls.log").exists());
        assert!(second_dir.path().join("calls.log").exists());
    }
}
