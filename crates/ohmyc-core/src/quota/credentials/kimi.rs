use super::{
    env_path, epoch_expired, flexible_expiry_epoch_seconds, home_join, non_empty_str, read_json, CredentialOutcome,
    EARLY_EXPIRY_MARGIN_SECONDS,
};

// ---------------------------------------------------------------------------
// Kimi
//
// `<kimi_home>/credentials/kimi-code.json`. Field names verified against
// CodexBar's KimiSettingsReader.swift: snake_case `access_token` /
// `refresh_token` / `expires_at` (epoch seconds, number or numeric string).
// We additionally accept camelCase variants defensively. Never write this
// file: Kimi rotates refresh tokens, so the CLI owns renewal. 60s margin.
// ---------------------------------------------------------------------------

pub fn kimi() -> CredentialOutcome {
    let Some(path) = env_path("OHMYC_QUOTA_KIMI_HOME")
        .or_else(|| home_join(".kimi-code"))
        .map(|h| h.join("credentials").join("kimi-code.json"))
    else {
        return CredentialOutcome::NotLoggedIn;
    };
    let Some(json) = read_json(&path) else {
        return CredentialOutcome::NotLoggedIn;
    };
    let token = non_empty_str(json.get("access_token"))
        .or_else(|| non_empty_str(json.get("accessToken")))
        .or_else(|| non_empty_str(json.get("token")));
    let Some(token) = token else {
        return CredentialOutcome::NotLoggedIn;
    };
    let expiry = json
        .get("expires_at")
        .or_else(|| json.get("expiresAt"))
        .and_then(flexible_expiry_epoch_seconds);
    if let Some(expires) = expiry {
        if epoch_expired(expires, EARLY_EXPIRY_MARGIN_SECONDS) {
            return CredentialOutcome::Expired;
        }
    }
    CredentialOutcome::Token(token)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::write_file;
    use super::*;
    use crate::quota::testutil::{EnvGuard, ENV_LOCK};
    use chrono::Utc;

    #[test]
    fn kimi_reads_snake_case_cli_credential() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        let future = Utc::now().timestamp() + 900;
        write_file(
            home.path(),
            "credentials/kimi-code.json",
            &format!(r#"{{"access_token":"kimi-at","refresh_token":"rt","expires_at":{future}}}"#),
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_KIMI_HOME", home.path().to_str().unwrap());
        assert_eq!(kimi(), CredentialOutcome::Token("kimi-at".to_string()));
    }

    #[test]
    fn kimi_expired_token_reports_expired() {
        let _lock = ENV_LOCK.lock().unwrap();
        let home = tempfile::tempdir().unwrap();
        write_file(
            home.path(),
            "credentials/kimi-code.json",
            r#"{"access_token":"kimi-old","expires_at":1700000000}"#,
        );
        let _home = EnvGuard::set("OHMYC_QUOTA_KIMI_HOME", home.path().to_str().unwrap());
        assert_eq!(kimi(), CredentialOutcome::Expired);
    }
}
