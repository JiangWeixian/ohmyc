use super::{claude_home, env_string, non_empty_str, read_json};

// ---------------------------------------------------------------------------
// CC Host for Claude Code
//
// Claude Code's process environment wins over `<claude_home>/settings.json`.
// Automatic detection is restricted to HTTPS cchost.ai hosts so other
// Anthropic-compatible relays are never sent an unexpected `/v1/usage` request.
// The OHMYC pair also supports an explicitly configured HTTPS-compatible host.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CchostCredential {
    pub base_url: String,
    pub api_key: String,
}

pub fn cchost() -> Option<CchostCredential> {
    if let (Some(base_url), Some(api_key)) = (
        env_string("OHMYC_QUOTA_CCHOST_BASE_URL"),
        env_string("OHMYC_QUOTA_CCHOST_API_KEY"),
    ) {
        if cfg!(any(test, debug_assertions)) || base_url.starts_with("https://") {
            return Some(CchostCredential { base_url, api_key });
        }
    }

    let settings = claude_home().and_then(|home| read_json(&home.join("settings.json")));
    let settings_env = settings.as_ref().and_then(|json| json.get("env"));
    let base_url = env_string("ANTHROPIC_BASE_URL")
        .or_else(|| non_empty_str(settings_env.and_then(|env| env.get("ANTHROPIC_BASE_URL"))))?;
    if !is_cchost_url(&base_url) {
        return None;
    }
    let api_key = env_string("ANTHROPIC_AUTH_TOKEN")
        .or_else(|| env_string("ANTHROPIC_API_KEY"))
        .or_else(|| non_empty_str(settings_env.and_then(|env| env.get("ANTHROPIC_AUTH_TOKEN"))))
        .or_else(|| non_empty_str(settings_env.and_then(|env| env.get("ANTHROPIC_API_KEY"))))?;
    Some(CchostCredential { base_url, api_key })
}

fn is_cchost_url(base_url: &str) -> bool {
    let Some(authority) = base_url
        .trim()
        .strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
    else {
        return false;
    };
    let host = authority.split(':').next().unwrap_or("").trim_end_matches('.');
    host.eq_ignore_ascii_case("cchost.ai") || host.to_ascii_lowercase().ends_with(".cchost.ai")
}

#[cfg(test)]
mod tests {
    use super::super::test_support::write_file;
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};

    fn cchost_env(home: &tempfile::TempDir) -> Vec<EnvGuard> {
        vec![
            EnvGuard::set("OHMYC_QUOTA_CLAUDE_HOME", home.path().to_str().unwrap()),
            EnvGuard::unset("OHMYC_QUOTA_CCHOST_BASE_URL"),
            EnvGuard::unset("OHMYC_QUOTA_CCHOST_API_KEY"),
            EnvGuard::unset("ANTHROPIC_BASE_URL"),
            EnvGuard::unset("ANTHROPIC_AUTH_TOKEN"),
            EnvGuard::unset("ANTHROPIC_API_KEY"),
        ]
    }

    #[test]
    fn cchost_reads_claude_settings_env() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        let _env = cchost_env(&home);
        write_file(
            home.path(),
            "settings.json",
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://cchost.ai","ANTHROPIC_AUTH_TOKEN":"cc-from-settings"}}"#,
        );
        assert_eq!(
            cchost(),
            Some(CchostCredential {
                base_url: "https://cchost.ai".to_string(),
                api_key: "cc-from-settings".to_string(),
            })
        );
    }

    #[test]
    fn cchost_process_env_wins_over_settings() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        let _env = cchost_env(&home);
        write_file(
            home.path(),
            "settings.json",
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://cchost.ai","ANTHROPIC_AUTH_TOKEN":"from-settings"}}"#,
        );
        let _base = EnvGuard::set("ANTHROPIC_BASE_URL", "https://api.cchost.ai/custom");
        let _token = EnvGuard::set("ANTHROPIC_AUTH_TOKEN", "cc-from-env");
        assert_eq!(
            cchost(),
            Some(CchostCredential {
                base_url: "https://api.cchost.ai/custom".to_string(),
                api_key: "cc-from-env".to_string(),
            })
        );
    }

    #[test]
    fn cchost_does_not_claim_other_anthropic_relays() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        let _env = cchost_env(&home);
        write_file(
            home.path(),
            "settings.json",
            r#"{"env":{"ANTHROPIC_BASE_URL":"https://relay.example.com","ANTHROPIC_AUTH_TOKEN":"other-relay"}}"#,
        );
        assert_eq!(cchost(), None);
    }
}
