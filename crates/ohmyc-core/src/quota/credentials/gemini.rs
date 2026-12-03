use serde_json::Value;

use super::{env_path, epoch_millis_expired, home_join, non_empty_str, read_json, CredentialOutcome};

// ---------------------------------------------------------------------------
// Gemini
//
// `<gemini_home>/oauth_creds.json` → `access_token`; `expiry_date` is epoch
// milliseconds. We never use `refresh_token` (read-only policy).
// ---------------------------------------------------------------------------

pub fn gemini() -> CredentialOutcome {
    let Some(path) = env_path("OHMYC_QUOTA_GEMINI_HOME")
        .or_else(|| home_join(".gemini"))
        .map(|h| h.join("oauth_creds.json"))
    else {
        return CredentialOutcome::NotLoggedIn;
    };
    let Some(json) = read_json(&path) else {
        return CredentialOutcome::NotLoggedIn;
    };
    let Some(token) = non_empty_str(json.get("access_token")) else {
        return CredentialOutcome::NotLoggedIn;
    };
    if let Some(expiry_ms) = json.get("expiry_date").and_then(Value::as_f64) {
        if epoch_millis_expired(expiry_ms) {
            return CredentialOutcome::Expired;
        }
    }
    CredentialOutcome::Token(token)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{future_epoch_ms, past_epoch_ms, write_file};
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};

    #[test]
    fn gemini_expired_oauth_creds_report_expired() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            "oauth_creds.json",
            &format!(
                r#"{{"access_token":"ya29.old","refresh_token":"rt","expiry_date":{}}}"#,
                past_epoch_ms()
            ),
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_GEMINI_HOME", home.path().to_str().unwrap());
        assert_eq!(gemini(), CredentialOutcome::Expired);
    }

    #[test]
    fn gemini_valid_oauth_creds_yield_token() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            "oauth_creds.json",
            &format!(r#"{{"access_token":"ya29.fresh","expiry_date":{}}}"#, future_epoch_ms()),
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_GEMINI_HOME", home.path().to_str().unwrap());
        assert_eq!(gemini(), CredentialOutcome::Token("ya29.fresh".to_string()));
    }
}
