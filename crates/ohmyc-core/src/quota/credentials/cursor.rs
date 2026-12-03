use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

#[cfg(all(target_os = "macos", not(test)))]
use super::KEYCHAIN_TIMEOUT;
use super::{
    env_path, find_on_path, home_join, non_empty_str, read_json, run_with_timeout, CredentialOutcome,
    AGENT_STATUS_TIMEOUT,
};

// ---------------------------------------------------------------------------
// Cursor
//
// Chain:
// 1. macOS Keychain generic-password `cursor-access-token` (account
//    `cursor-user`) — the cursor-agent CLI persists its session there (raw
//    JWT, sibling `cursor-refresh-token` entry untouched). Read via
//    /usr/bin/security, same no-prompt pattern as Claude.
// 2. The Cursor CLI (`cursor-agent`) — running `status --format json`; only
//    builds that both authenticate (`isAuthenticated: true`) and expose
//    `auth.accessToken` in stdout are trusted (current builds report booleans
//    only). The bare `agent` name is deliberately not searched: Grok's CLI
//    installs an `agent` binary too, and we must not execute a foreign tool
//    every poll. Binary lookup: env `OHMYC_QUOTA_CURSOR_AGENT` → PATH
//    (`cursor-agent`) → well-known install dirs, because a Finder-launched
//    app inherits launchd's sparse PATH and misses ~/.local/bin where the
//    installer puts cursor-agent.
// 3. `auth.json` written by `cursor-agent login` under the platform config
//    home (`$XDG_CONFIG_HOME/cursor` / `~/.config/cursor`, `%APPDATA%\cursor`
//    on Windows; older builds used `~/.cursor`). Current macOS builds moved
//    to the keychain instead, so this mainly covers Linux/Windows and legacy
//    installs. Path overridable via `OHMYC_QUOTA_CURSOR_AUTH_JSON`.
// 4. The IDE's `state.vscdb` SQLite db, opened read-only + immutable so we
//    never create WAL files in Cursor's directory:
//    `SELECT value FROM ItemTable WHERE key = 'cursorAuth/accessToken'`.
//    Path overridable via `OHMYC_QUOTA_CURSOR_STATE_DB`.
// ---------------------------------------------------------------------------

pub fn cursor() -> CredentialOutcome {
    if let Some(token) = cursor_keychain_token() {
        return CredentialOutcome::Token(token);
    }
    if let Some(token) = cursor_from_agent_cli() {
        return CredentialOutcome::Token(token);
    }
    if let Some(token) = cursor_from_auth_json() {
        return CredentialOutcome::Token(token);
    }
    cursor_from_state_db()
}

fn cursor_auth_json_candidates() -> Vec<PathBuf> {
    let mut candidates = vec![];
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".config/cursor/auth.json"));
        candidates.push(home.join(".cursor/auth.json"));
    }
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        candidates.insert(0, PathBuf::from(appdata).join("cursor").join("auth.json"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        candidates.insert(0, xdg.join("cursor").join("auth.json"));
    }
    candidates
}

fn cursor_from_auth_json() -> Option<String> {
    if let Some(path) = env_path("OHMYC_QUOTA_CURSOR_AUTH_JSON") {
        let json = read_json(&path)?;
        return non_empty_str(json.get("accessToken"));
    }
    // A file that exists but lacks a usable token must not hide the next
    // candidate (stale configs are common across reinstalls).
    cursor_auth_json_candidates().into_iter().find_map(|path| {
        if path.is_file() {
            read_json(&path).and_then(|json| non_empty_str(json.get("accessToken")))
        } else {
            None
        }
    })
}

/// `cursor-access-token` / `cursor-user` in the login keychain. The value is
/// the raw access token (a JWT), not a JSON envelope. Hard-capped at 3s like
/// the Claude read: if macOS ever decides to prompt, we give up instead of
/// hanging the fetch. Disabled under cfg(test) — hermetic tests never touch
/// the real keychain.
fn cursor_keychain_token() -> Option<String> {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let mut command = Command::new("/usr/bin/security");
        command
            .arg("find-generic-password")
            .arg("-s")
            .arg("cursor-access-token")
            .arg("-a")
            .arg("cursor-user")
            .arg("-w");
        let output = run_with_timeout(command, KEYCHAIN_TIMEOUT)?;
        if !output.status.success() {
            return None;
        }
        let token = String::from_utf8(output.stdout).ok()?.trim().to_string();
        if token.is_empty() {
            None
        } else {
            Some(token)
        }
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        None
    }
}

fn cursor_agent_binary() -> Option<PathBuf> {
    env_path("OHMYC_QUOTA_CURSOR_AGENT")
        .or_else(|| find_on_path(&["cursor-agent"]))
        .or_else(|| {
            // GUI apps get launchd's PATH (/usr/bin:/bin:...), which misses
            // user-local bins. Probe the installer's default locations.
            let mut candidates = vec![];
            if let Some(home) = dirs::home_dir() {
                candidates.push(home.join(".local/bin/cursor-agent"));
            }
            candidates.push(PathBuf::from("/opt/homebrew/bin/cursor-agent"));
            candidates.push(PathBuf::from("/usr/local/bin/cursor-agent"));
            candidates.into_iter().find(|p| p.is_file())
        })
}

fn cursor_from_agent_cli() -> Option<String> {
    let binary = cursor_agent_binary()?;
    let mut command = Command::new(binary);
    command.arg("status").arg("--format").arg("json");
    let output = run_with_timeout(command, AGENT_STATUS_TIMEOUT)?;
    if !output.status.success() {
        return None;
    }
    let json: Value = serde_json::from_slice(&output.stdout).ok()?;
    // `agent` is a contested binary name (Grok's CLI installs one too) — only
    // trust stdout that looks like a Cursor status payload.
    json.get("isAuthenticated").and_then(Value::as_bool).filter(|ok| *ok)?;
    non_empty_str(json.get("auth").and_then(|a| a.get("accessToken")))
}

fn cursor_state_db_path() -> Option<PathBuf> {
    if let Some(path) = env_path("OHMYC_QUOTA_CURSOR_STATE_DB") {
        return Some(path);
    }
    let rel = "User/globalStorage/state.vscdb";
    #[cfg(target_os = "macos")]
    {
        home_join(&format!("Library/Application Support/Cursor/{rel}"))
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("Cursor").join(rel))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| home_join(".config"))?;
        Some(base.join("Cursor").join(rel))
    }
}

fn cursor_from_state_db() -> CredentialOutcome {
    let Some(path) = cursor_state_db_path() else {
        return CredentialOutcome::NotLoggedIn;
    };
    if !path.is_file() {
        return CredentialOutcome::NotLoggedIn;
    }
    // `mode=ro&immutable=1`: read-only and no WAL sidecars, so opening the db
    // leaves zero footprints in Cursor's directory.
    let escaped = path
        .display()
        .to_string()
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23");
    let uri = format!("file:{escaped}?mode=ro&immutable=1");
    let conn = rusqlite::Connection::open_with_flags(
        &uri,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    );
    let Ok(conn) = conn else {
        return CredentialOutcome::NotLoggedIn;
    };
    let token: Option<String> = conn
        .query_row(
            "SELECT value FROM ItemTable WHERE key = 'cursorAuth/accessToken'",
            [],
            |row| row.get(0),
        )
        .ok();
    match token {
        Some(token) if !token.trim().is_empty() => CredentialOutcome::Token(token),
        _ => CredentialOutcome::NotLoggedIn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};

    #[test]
    fn cursor_reads_token_from_state_db() {
        let _lock = ENV_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("state.vscdb");
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute("CREATE TABLE ItemTable (key TEXT PRIMARY KEY, value TEXT)", [])
            .unwrap();
        conn.execute(
            "INSERT INTO ItemTable (key, value) VALUES ('cursorAuth/accessToken', 'cursor-at')",
            [],
        )
        .unwrap();
        drop(conn);
        let _db = EnvGuard::set("OHMYC_QUOTA_CURSOR_STATE_DB", db_path.to_str().unwrap());
        let _agent = EnvGuard::set("OHMYC_QUOTA_CURSOR_AGENT", "/nonexistent/agent");
        let _auth_json = EnvGuard::set("OHMYC_QUOTA_CURSOR_AUTH_JSON", "/nonexistent/auth.json");
        assert_eq!(cursor(), CredentialOutcome::Token("cursor-at".to_string()));
        // The immutable read must not leave WAL sidecars behind.
        assert!(!db_path.with_extension("vscdb-wal").exists());
        assert!(!db_path.with_extension("vscdb-shm").exists());
    }

    #[test]
    fn cursor_reads_token_from_auth_json() {
        let _lock = ENV_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let auth_path = dir.path().join("auth.json");
        std::fs::write(&auth_path, r#"{"accessToken":"cursor-json-at"}"#).unwrap();
        let _agent = EnvGuard::set("OHMYC_QUOTA_CURSOR_AGENT", "/nonexistent/agent");
        let _auth_json = EnvGuard::set("OHMYC_QUOTA_CURSOR_AUTH_JSON", auth_path.to_str().unwrap());
        let _db = EnvGuard::set("OHMYC_QUOTA_CURSOR_STATE_DB", "/nonexistent/state.vscdb");
        assert_eq!(cursor(), CredentialOutcome::Token("cursor-json-at".to_string()));
    }

    #[test]
    fn cursor_missing_everything_is_not_logged_in() {
        let _lock = ENV_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let _db = EnvGuard::set(
            "OHMYC_QUOTA_CURSOR_STATE_DB",
            dir.path().join("state.vscdb").to_str().unwrap(),
        );
        let _agent = EnvGuard::set("OHMYC_QUOTA_CURSOR_AGENT", "/nonexistent/agent");
        let _auth_json = EnvGuard::set("OHMYC_QUOTA_CURSOR_AUTH_JSON", "/nonexistent/auth.json");
        assert_eq!(cursor(), CredentialOutcome::NotLoggedIn);
    }
}
