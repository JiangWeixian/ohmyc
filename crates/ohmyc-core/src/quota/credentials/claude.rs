use std::path::PathBuf;

use serde_json::Value;

use super::{env_path, epoch_millis_expired, non_empty_str, CredentialOutcome};

// ---------------------------------------------------------------------------
// Claude
//
// Chain: env `CLAUDE_CODE_OAUTH_TOKEN` → macOS Keychain entry
// "Claude Code-credentials" (via /usr/bin/security, no Security-framework
// prompt) → `<claude_home>/.credentials.json`. The JSON shape in both stores
// is `{ "claudeAiOauth": { "accessToken", "expiresAt" (epoch ms) } }`.
// ---------------------------------------------------------------------------

pub fn claude_home() -> Option<PathBuf> {
    env_path("OHMYC_QUOTA_CLAUDE_HOME").or_else(|| crate::claude_home::resolve().ok())
}

pub fn claude() -> CredentialOutcome {
    if let Ok(token) = std::env::var("CLAUDE_CODE_OAUTH_TOKEN") {
        if let Some(token) = non_empty_str(Some(&Value::String(token))) {
            return CredentialOutcome::Token(token);
        }
    }
    if let Some(blob) = claude_keychain_blob() {
        if let Some(outcome) = claude_from_json_str(&blob) {
            return outcome;
        }
    }
    let Some(path) = claude_home().map(|h| h.join(".credentials.json")) else {
        return CredentialOutcome::NotLoggedIn;
    };
    let Some(text) = std::fs::read_to_string(path).ok() else {
        return CredentialOutcome::NotLoggedIn;
    };
    claude_from_json_str(&text).unwrap_or(CredentialOutcome::NotLoggedIn)
}

fn claude_from_json_str(text: &str) -> Option<CredentialOutcome> {
    let json: Value = serde_json::from_str(text).ok()?;
    let oauth = json.get("claudeAiOauth")?;
    let token = non_empty_str(oauth.get("accessToken"))?;
    if let Some(expires_ms) = oauth.get("expiresAt").and_then(Value::as_f64) {
        if epoch_millis_expired(expires_ms) {
            return Some(CredentialOutcome::Expired);
        }
    }
    Some(CredentialOutcome::Token(token))
}

/// Read the `Claude Code-credentials` generic-password entry through the
/// `security` CLI. Claude Code wrote its own ACL onto the entry, so this path
/// does not pop an authorization dialog. Hard-capped at 3s: if macOS decides
/// to prompt anyway, we give up instead of hanging the fetch.
///
/// Disabled under `cfg(test)` so hermetic tests can never touch the real
/// keychain of a developer machine or CI runner.
fn claude_keychain_blob() -> Option<String> {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let mut command = std::process::Command::new("/usr/bin/security");
        command
            .arg("find-generic-password")
            .arg("-s")
            .arg("Claude Code-credentials")
            .arg("-w");
        let output = super::run_with_timeout(command, super::KEYCHAIN_TIMEOUT)?;
        if !output.status.success() {
            return None;
        }
        let blob = String::from_utf8(output.stdout).ok()?.trim().to_string();
        if blob.is_empty() {
            None
        } else {
            Some(blob)
        }
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{future_epoch_ms, past_epoch_ms, write_file};
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};

    #[test]
    fn claude_reads_credentials_json_from_quota_home_override() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            ".credentials.json",
            &format!(
                r#"{{"claudeAiOauth":{{"accessToken":"sk-ant-test","expiresAt":{}}}}}"#,
                future_epoch_ms()
            ),
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_CLAUDE_HOME", home.path().to_str().unwrap());
        let _token = EnvGuard::unset("CLAUDE_CODE_OAUTH_TOKEN");
        assert_eq!(claude(), CredentialOutcome::Token("sk-ant-test".to_string()));
    }

    #[test]
    fn claude_env_token_wins_over_file() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            ".credentials.json",
            r#"{"claudeAiOauth":{"accessToken":"from-file"}}"#,
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_CLAUDE_HOME", home.path().to_str().unwrap());
        let _token = EnvGuard::set("CLAUDE_CODE_OAUTH_TOKEN", "from-env");
        assert_eq!(claude(), CredentialOutcome::Token("from-env".to_string()));
    }

    #[test]
    fn claude_expired_credentials_report_expired() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            ".credentials.json",
            &format!(
                r#"{{"claudeAiOauth":{{"accessToken":"sk-ant-old","expiresAt":{}}}}}"#,
                past_epoch_ms()
            ),
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_CLAUDE_HOME", home.path().to_str().unwrap());
        let _token = EnvGuard::unset("CLAUDE_CODE_OAUTH_TOKEN");
        assert_eq!(claude(), CredentialOutcome::Expired);
    }

    #[test]
    fn claude_missing_everything_is_not_logged_in() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        let _home = EnvGuard::set("OHMYC_QUOTA_CLAUDE_HOME", home.path().to_str().unwrap());
        let _token = EnvGuard::unset("CLAUDE_CODE_OAUTH_TOKEN");
        assert_eq!(claude(), CredentialOutcome::NotLoggedIn);
    }
}
