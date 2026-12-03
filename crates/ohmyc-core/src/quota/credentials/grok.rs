use serde_json::Value;

use super::{
    env_path, epoch_expired, flexible_expiry_epoch_seconds, home_join, non_empty_str, read_json, CredentialOutcome,
    EARLY_EXPIRY_MARGIN_SECONDS,
};

// ---------------------------------------------------------------------------
// Grok
//
// `<grok_home>/auth.json`: a map keyed by OIDC issuer (e.g.
// `https://auth.x.ai::<uuid>`). We take the entry whose issuer contains
// `auth.x.ai` (first entry with a `key` field as fallback); `key` is the
// access token. `expires_at` may be RFC3339 or epoch (s/ms) — 60s margin.
// ---------------------------------------------------------------------------

pub fn grok() -> CredentialOutcome {
    let Some(path) = env_path("OHMYC_QUOTA_GROK_HOME")
        .or_else(|| home_join(".grok"))
        .map(|h| h.join("auth.json"))
    else {
        return CredentialOutcome::NotLoggedIn;
    };
    let Some(json) = read_json(&path) else {
        return CredentialOutcome::NotLoggedIn;
    };
    let Some(entries) = json.as_object() else {
        return CredentialOutcome::NotLoggedIn;
    };
    let has_key = |v: &Value| non_empty_str(v.get("key")).is_some();
    let entry = entries
        .iter()
        .find(|(issuer, v)| issuer.contains("auth.x.ai") && has_key(v))
        .or_else(|| entries.iter().find(|(_, v)| has_key(v)));
    let Some((_, entry)) = entry else {
        return CredentialOutcome::NotLoggedIn;
    };
    let Some(token) = non_empty_str(entry.get("key")) else {
        return CredentialOutcome::NotLoggedIn;
    };
    if let Some(expires) = entry.get("expires_at").and_then(flexible_expiry_epoch_seconds) {
        if epoch_expired(expires, EARLY_EXPIRY_MARGIN_SECONDS) {
            return CredentialOutcome::Expired;
        }
    }
    CredentialOutcome::Token(token)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{future_epoch_ms, write_file};
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};
    use chrono::Utc;

    #[test]
    fn grok_picks_auth_x_ai_entry_and_checks_expiry() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        let future = (Utc::now().timestamp() + 3600).to_string();
        write_file(
            home.path(),
            "auth.json",
            &format!(
                r#"{{"https://other.example.com::u1":{{"key":"other"}},
                 "https://auth.x.ai::u2":{{"key":"grok-at","expires_at":"{future}"}}}}"#
            ),
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_GROK_HOME", home.path().to_str().unwrap());
        assert_eq!(grok(), CredentialOutcome::Token("grok-at".to_string()));
    }

    #[test]
    fn grok_rfc3339_past_expiry_reports_expired() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            "auth.json",
            r#"{"https://auth.x.ai::u2":{"key":"grok-old","expires_at":"2020-01-01T00:00:00Z"}}"#,
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_GROK_HOME", home.path().to_str().unwrap());
        assert_eq!(grok(), CredentialOutcome::Expired);
    }

    #[test]
    fn grok_epoch_millis_expiry_is_understood() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            "auth.json",
            &format!(
                r#"{{"https://auth.x.ai::u2":{{"key":"grok-at","expires_at":{}}}}}"#,
                future_epoch_ms()
            ),
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_GROK_HOME", home.path().to_str().unwrap());
        assert_eq!(grok(), CredentialOutcome::Token("grok-at".to_string()));
    }
}
