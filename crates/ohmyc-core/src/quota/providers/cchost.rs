//! CC Host quota for Claude Code endpoints.
//!
//! `GET {ANTHROPIC_BASE_URL}/v1/usage` is CC Host's documented, read-only API.
//! It returns the latest upstream quota snapshot for every account attached to
//! the endpoint. Only Claude nodes are used here. If an endpoint has multiple
//! Claude accounts, each window keeps the highest utilization, matching the
//! conservative pressure signal exposed by CC Host's `summary.maxUtilization`.

use serde::Deserialize;

use crate::quota::credentials::CchostCredential;
use crate::quota::http;
use crate::quota::types::{
    MeterKind, Provenance, QuotaProvider, SnapshotStatus, UsageMeter, UsageSnapshot, UsageWindow, WindowKind,
};

const SESSION_WINDOW_SECONDS: u64 = 18000;
const WEEKLY_WINDOW_SECONDS: u64 = 604800;

pub(crate) fn fetch(credential: &CchostCredential) -> UsageSnapshot {
    let url = format!("{}/v1/usage", credential.base_url.trim_end_matches('/'));
    let headers = [("x-api-key", credential.api_key.as_str())];
    let mut snapshot = super::finish(
        QuotaProvider::Claude,
        http::get_json(&url, &headers, http::DEFAULT_TIMEOUT),
        parse_response,
    );
    snapshot.provenance = Provenance::OfficialEndpoint;
    snapshot
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CchostUsageResponse {
    nodes: Option<Vec<CchostNode>>,
    // The control-plane OpenAPI calls this collection `accounts`; the public
    // endpoint documentation calls it `nodes`. Accept both response envelopes.
    accounts: Option<Vec<CchostNode>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CchostNode {
    account_type: Option<String>,
    usage: Option<CchostUsage>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CchostUsage {
    five_hour: Option<CchostWindow>,
    seven_day: Option<CchostWindow>,
    seven_day_opus: Option<CchostWindow>,
    seven_day_sonnet: Option<CchostWindow>,
    extra_usage: Option<CchostExtraUsage>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CchostWindow {
    utilization: Option<f64>,
    resets_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CchostExtraUsage {
    is_enabled: Option<bool>,
    used_credits: Option<f64>,
    monthly_limit: Option<f64>,
    currency: Option<String>,
}

fn sanitize_utilization(utilization: Option<f64>) -> Option<f64> {
    utilization.map(|value| value.clamp(0.0, 100.0))
}

fn merge_window(
    windows: &mut Vec<UsageWindow>,
    source: &Option<CchostWindow>,
    kind: WindowKind,
    label: &str,
    window_seconds: u64,
    model: Option<&str>,
) {
    let Some(source) = source else {
        return;
    };
    let candidate = UsageWindow {
        kind,
        label: label.to_string(),
        used_percent: sanitize_utilization(source.utilization),
        resets_at: super::parse_rfc3339(source.resets_at.as_ref()),
        window_seconds: Some(window_seconds),
        model: model.map(ToOwned::to_owned),
    };
    let Some(existing) = windows
        .iter_mut()
        .find(|window| window.kind == kind && window.model == candidate.model)
    else {
        windows.push(candidate);
        return;
    };
    let replace = match (candidate.used_percent, existing.used_percent) {
        (Some(candidate), Some(existing)) => candidate > existing,
        (Some(_), None) => true,
        _ => false,
    };
    if replace {
        existing.used_percent = candidate.used_percent;
        existing.resets_at = candidate.resets_at;
    }
}

fn sum_optional(total: &mut Option<f64>, value: Option<f64>) {
    if let Some(value) = value {
        *total = Some(total.unwrap_or(0.0) + value);
    }
}

pub(crate) fn parse_response(body: &str) -> Result<UsageSnapshot, String> {
    let response: CchostUsageResponse =
        serde_json::from_str(body).map_err(|e| format!("failed to parse CC Host usage response: {e}"))?;
    let nodes = response.nodes.or(response.accounts).unwrap_or_default();
    let mut windows = Vec::new();
    let mut used_credits = None;
    let mut monthly_limit = None;
    let mut currency = None;

    for node in nodes {
        if !node
            .account_type
            .as_deref()
            .is_some_and(|kind| kind.to_ascii_lowercase().starts_with("claude"))
        {
            continue;
        }
        let Some(usage) = node.usage else {
            continue;
        };
        merge_window(
            &mut windows,
            &usage.five_hour,
            WindowKind::Session,
            "5h",
            SESSION_WINDOW_SECONDS,
            None,
        );
        merge_window(
            &mut windows,
            &usage.seven_day,
            WindowKind::Weekly,
            "Weekly",
            WEEKLY_WINDOW_SECONDS,
            None,
        );
        merge_window(
            &mut windows,
            &usage.seven_day_opus,
            WindowKind::Weekly,
            "Weekly",
            WEEKLY_WINDOW_SECONDS,
            Some("opus"),
        );
        merge_window(
            &mut windows,
            &usage.seven_day_sonnet,
            WindowKind::Weekly,
            "Weekly",
            WEEKLY_WINDOW_SECONDS,
            Some("sonnet"),
        );
        if let Some(extra) = usage.extra_usage {
            if extra.is_enabled.unwrap_or(false) {
                sum_optional(&mut used_credits, extra.used_credits);
                sum_optional(&mut monthly_limit, extra.monthly_limit);
                if currency.is_none() {
                    currency = extra.currency;
                }
            }
        }
    }

    let mut meters = Vec::new();
    if let Some(value) = used_credits {
        meters.push(UsageMeter {
            label: "Extra usage".to_string(),
            value,
            kind: MeterKind::Dollars,
            currency: Some(currency.clone().unwrap_or_else(|| "USD".to_string())),
        });
    }
    if let Some(value) = monthly_limit {
        meters.push(UsageMeter {
            label: "Extra usage limit".to_string(),
            value,
            kind: MeterKind::Dollars,
            currency: Some(currency.unwrap_or_else(|| "USD".to_string())),
        });
    }

    if windows.is_empty() && meters.is_empty() {
        let mut snapshot = UsageSnapshot::with_status(
            QuotaProvider::Claude,
            SnapshotStatus::Unsupported {
                message: Some("CC Host returned no Claude quota snapshots".to_string()),
            },
        );
        snapshot.provenance = Provenance::OfficialEndpoint;
        return Ok(snapshot);
    }

    let mut snapshot = UsageSnapshot::ok(QuotaProvider::Claude, windows, meters, None);
    snapshot.provenance = Provenance::OfficialEndpoint;
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::testutil::{EnvGuard, MiniServer, ENV_LOCK};

    const FIXTURE: &str = include_str!("../fixtures/cchost_usage.json");

    #[test]
    fn fixture_uses_highest_claude_utilization_and_sums_extra_usage() {
        let snapshot = parse_response(FIXTURE).unwrap();
        assert_eq!(snapshot.provider, QuotaProvider::Claude);
        assert_eq!(snapshot.provenance, Provenance::OfficialEndpoint);
        assert!(matches!(snapshot.status, SnapshotStatus::Ok));
        assert_eq!(snapshot.windows.len(), 4);

        let session = snapshot
            .windows
            .iter()
            .find(|window| window.kind == WindowKind::Session)
            .unwrap();
        assert_eq!(session.used_percent, Some(67.0));
        assert_eq!(session.resets_at.unwrap().to_rfc3339(), "2026-11-26T14:00:00+00:00");

        let weekly = snapshot
            .windows
            .iter()
            .find(|window| window.kind == WindowKind::Weekly && window.model.is_none())
            .unwrap();
        assert_eq!(weekly.used_percent, Some(54.0));
        let sonnet = snapshot
            .windows
            .iter()
            .find(|window| window.model.as_deref() == Some("sonnet"))
            .unwrap();
        assert_eq!(sonnet.used_percent, Some(12.0));
        let opus = snapshot
            .windows
            .iter()
            .find(|window| window.model.as_deref() == Some("opus"))
            .unwrap();
        assert_eq!(opus.used_percent, Some(5.0));

        assert_eq!(snapshot.meters.len(), 2);
        assert_eq!(snapshot.meters[0].value, 10.0);
        assert_eq!(snapshot.meters[1].value, 75.0);
    }

    #[test]
    fn control_plane_accounts_envelope_is_supported() {
        let snapshot = parse_response(
            r#"{"accounts":[{"accountType":"claude","usage":{
                "fiveHour":{"utilization":31,"resetsAt":null},
                "sevenDay":null,"sevenDayOpus":null,"sevenDaySonnet":null,"extraUsage":null
            }}],"summary":{"maxUtilization":31}}"#,
        )
        .unwrap();
        assert_eq!(snapshot.windows.len(), 1);
        assert_eq!(snapshot.windows[0].used_percent, Some(31.0));
    }

    #[test]
    fn response_without_claude_nodes_is_unsupported_instead_of_empty_success() {
        let snapshot = parse_response(r#"{"nodes":[],"summary":{"maxUtilization":null}}"#).unwrap();
        assert!(matches!(snapshot.status, SnapshotStatus::Unsupported { .. }));
        assert_eq!(snapshot.provenance, Provenance::OfficialEndpoint);
    }

    #[test]
    fn fetch_uses_documented_path_and_api_key_header() {
        let _lock = ENV_LOCK.lock().unwrap();
        let server = MiniServer::respond(200, &[], FIXTURE);
        let credential = CchostCredential {
            base_url: server.url.clone(),
            api_key: "cc-test-key".to_string(),
        };
        let snapshot = fetch(&credential);
        assert!(matches!(snapshot.status, SnapshotStatus::Ok));
        assert_eq!(snapshot.provenance, Provenance::OfficialEndpoint);
        let requests = server.requests();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].starts_with("GET /v1/usage HTTP/1.1\r\n"));
        assert!(requests[0].to_ascii_lowercase().contains("x-api-key: cc-test-key"));
    }

    #[test]
    fn fetch_maps_401_to_token_expired_with_official_provenance() {
        let _lock = ENV_LOCK.lock().unwrap();
        let server = MiniServer::respond(401, &[], r#"{"error":"unauthorized"}"#);
        let credential = CchostCredential {
            base_url: server.url.clone(),
            api_key: "expired-test-key".to_string(),
        };
        let snapshot = fetch(&credential);
        assert!(matches!(snapshot.status, SnapshotStatus::TokenExpired));
        assert_eq!(snapshot.provenance, Provenance::OfficialEndpoint);
    }

    #[test]
    fn explicit_cchost_env_drives_claude_quota_fetch() {
        let _lock = ENV_LOCK.lock().unwrap();
        let server = MiniServer::respond(200, &[], FIXTURE);
        let _base = EnvGuard::set("OHMYC_QUOTA_CCHOST_BASE_URL", &server.url);
        let _key = EnvGuard::set("OHMYC_QUOTA_CCHOST_API_KEY", "cc-test-key");
        let snapshot = crate::quota::providers::claude::ClaudeQuota::new().fetch();
        assert!(matches!(snapshot.status, SnapshotStatus::Ok));
        assert_eq!(snapshot.provenance, Provenance::OfficialEndpoint);
        assert_eq!(snapshot.windows.len(), 4);
    }
}
