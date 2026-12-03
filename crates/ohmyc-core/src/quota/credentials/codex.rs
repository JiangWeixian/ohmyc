use std::path::PathBuf;

use super::{env_path, non_empty_str, read_json};

/// Codex needs the ChatGPT account id as a request header alongside the
/// bearer token, so its resolver carries both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexTokens {
    pub access_token: String,
    pub account_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodexOutcome {
    Tokens(CodexTokens),
    NotLoggedIn,
}
// ---------------------------------------------------------------------------
// Codex
//
// `<codex_home>/auth.json` → `tokens.access_token` + `tokens.account_id`.
// No local expiry precheck: the wham usage endpoint answers 401 for stale
// tokens and we map that to TokenExpired.
// ---------------------------------------------------------------------------

pub fn codex_home() -> Option<PathBuf> {
    env_path("OHMYC_QUOTA_CODEX_HOME").or_else(|| crate::providers::paths::codex_home().ok())
}

pub fn codex() -> CodexOutcome {
    let Some(path) = codex_home().map(|h| h.join("auth.json")) else {
        return CodexOutcome::NotLoggedIn;
    };
    let Some(json) = read_json(&path) else {
        return CodexOutcome::NotLoggedIn;
    };
    let tokens = json.get("tokens");
    let Some(access_token) = non_empty_str(tokens.and_then(|t| t.get("access_token"))) else {
        return CodexOutcome::NotLoggedIn;
    };
    CodexOutcome::Tokens(CodexTokens {
        access_token,
        account_id: non_empty_str(tokens.and_then(|t| t.get("account_id"))),
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_support::write_file;
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};

    #[test]
    fn codex_reads_tokens_and_account_id() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            "auth.json",
            r#"{"tokens":{"access_token":"codex-at","account_id":"acc-123","refresh_token":"rt"}}"#,
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_CODEX_HOME", home.path().to_str().unwrap());
        assert_eq!(
            codex(),
            CodexOutcome::Tokens(CodexTokens {
                access_token: "codex-at".to_string(),
                account_id: Some("acc-123".to_string()),
            })
        );
    }

    #[test]
    fn codex_missing_auth_json_is_not_logged_in() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        let _home = EnvGuard::set("OHMYC_QUOTA_CODEX_HOME", home.path().to_str().unwrap());
        assert_eq!(codex(), CodexOutcome::NotLoggedIn);
    }
}
