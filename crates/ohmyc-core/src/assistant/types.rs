//! Assistant panel domain and wire types. Everything serializes to
//! camelCase JSON: host plugins write `HostEvent` frames, the frontend reads
//! `AssistantSnapshot`.

use serde::{Deserialize, Serialize};

use super::mapping::AssistantAgentId;
use crate::quota::types::QuotaProvider;

/// Version of the NDJSON frames host plugins send. Frames with another
/// version are rejected whole.
pub const WIRE_VERSION: u64 = 1;

/// Row identity. For Codex and OpenCode `session_id` is the host's own id.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionKey {
    pub agent: AssistantAgentId,
    pub session_id: String,
}

/// Total order over a session's turns, taken from host metadata only, never
/// from arrival time. Field order is the comparison order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnOrder {
    pub host_started_at_ms: i64,
    pub turn_id: String,
}

/// Where a session can be reopened.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SessionLocator {
    TmuxPane {
        socket_path: Option<String>,
        pane_id: String,
        client_pid: i32,
        client_tty: Option<String>,
        host_bundle_id: Option<String>,
        host_pid: Option<i32>,
        host_window_id: Option<String>,
        host_terminal_id: Option<String>,
        bound_at_ms: i64,
    },
    GhosttyTerminal {
        host_pid: i32,
        client_pid: i32,
        tty: String,
        window_id: String,
        terminal_id: String,
    },
    CodexThread {
        thread_id: String,
    },
    /// An open client. Some desktop hosts can locate it by the session key alone.
    Attached,
    /// The reporting client has left this session.
    #[default]
    None,
}

impl SessionLocator {
    /// True when both locators point at the same tmux pane and client process,
    /// ignoring heartbeat timestamp (`bound_at_ms`) refreshes.
    pub fn same_tmux_binding(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (
                Self::TmuxPane {
                    socket_path: s1,
                    pane_id: p1,
                    client_pid: pid1,
                    ..
                },
                Self::TmuxPane {
                    socket_path: s2,
                    pane_id: p2,
                    client_pid: pid2,
                    ..
                },
            ) if s1 == s2 && p1 == p2 && pid1 == pid2
        )
    }
}

/// Codex thread ids are 36-char UUIDs; anything else cannot open `codex://threads/<id>`.
pub fn is_codex_thread_id(id: &str) -> bool {
    is_uuid(id)
}

/// Desktop hook, lock and Hub URLs all use the bare lowercase conversation UUID.
pub fn is_antigravity_session_id(id: &str) -> bool {
    is_uuid(id) && !id.bytes().any(|b| b.is_ascii_uppercase())
}

pub fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.as_bytes()[8] == b'-'
        && id.as_bytes()[13] == b'-'
        && id.as_bytes()[18] == b'-'
        && id.as_bytes()[23] == b'-'
        && id
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 8 | 13 | 18 | 23) || b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TurnOutcome {
    Replied,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApprovalOutcome {
    Approved,
    Denied,
    Cancelled,
}

/// One request in a host's pending-approval snapshot. `key` is already the
/// root session; hosts resolve subagents before sending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingApprovalSnapshot {
    pub key: SessionKey,
    pub request_id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub subagent_session_id: Option<String>,
    pub occurred_at_ms: i64,
}

/// A validated event from a host. `source_id` names one host server
/// instance, so a snapshot from one server never touches another's requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum HostEvent {
    /// Submitting the next prompt acknowledges an earlier reply, even if
    /// another hook subsequently blocks the model request.
    PromptSubmitted { key: SessionKey, turn_order: TurnOrder },
    TurnStarted {
        event_id: String,
        key: SessionKey,
        turn_order: TurnOrder,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        cwd: Option<String>,
        #[serde(default)]
        project: Option<String>,
        occurred_at_ms: i64,
    },
    TurnFinished {
        event_id: String,
        key: SessionKey,
        turn_order: TurnOrder,
        outcome: TurnOutcome,
        #[serde(default)]
        reply_preview: Option<String>,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        cwd: Option<String>,
        #[serde(default)]
        project: Option<String>,
        occurred_at_ms: i64,
    },
    ApprovalRequested {
        event_id: String,
        key: SessionKey,
        source_id: String,
        request_id: String,
        #[serde(default)]
        summary: String,
        #[serde(default)]
        subagent_session_id: Option<String>,
        occurred_at_ms: i64,
    },
    ApprovalResolved {
        event_id: String,
        key: SessionKey,
        source_id: String,
        request_id: String,
        outcome: ApprovalOutcome,
        occurred_at_ms: i64,
    },
    SyncPendingApprovals {
        agent: AssistantAgentId,
        source_id: String,
        active_requests: Vec<PendingApprovalSnapshot>,
        snapshot_started_at_ms: i64,
    },
    ClientBound {
        event_id: String,
        key: SessionKey,
        locator: SessionLocator,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        cwd: Option<String>,
        occurred_at_ms: i64,
    },
    /// A host without a lasting connection (one-shot hooks) says a session
    /// is open or has ended. The report stands until it is withdrawn or
    /// goes stale.
    SessionReported {
        event_id: String,
        key: SessionKey,
        open: bool,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        cwd: Option<String>,
        occurred_at_ms: i64,
    },
    MetadataUpdated {
        event_id: String,
        key: SessionKey,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        cwd: Option<String>,
        #[serde(default)]
        project: Option<String>,
        occurred_at_ms: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    /// Not JSON, or not a known event shape.
    Malformed(String),
    /// Valid JSON carrying a wire version this build does not speak.
    UnsupportedVersion(Option<u64>),
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(reason) => write!(f, "malformed frame: {reason}"),
            Self::UnsupportedVersion(Some(v)) => write!(f, "unsupported wire version {v}"),
            Self::UnsupportedVersion(None) => write!(f, "frame has no wire version"),
        }
    }
}

/// Parse one NDJSON line. Unknown fields are ignored; the version is checked
/// before the body so a newer plugin never half-applies.
pub fn parse_frame(line: &str) -> Result<HostEvent, FrameError> {
    let value: serde_json::Value = serde_json::from_str(line).map_err(|e| FrameError::Malformed(e.to_string()))?;
    let version = value.get("v").and_then(serde_json::Value::as_u64);
    if version != Some(WIRE_VERSION) {
        return Err(FrameError::UnsupportedVersion(version));
    }
    // T3 threads are attested by the local read-only database, never by hooks.
    if ["/key/agent", "/agent"]
        .iter()
        .any(|path| value.pointer(path).and_then(|v| v.as_str()) == Some("t3code"))
    {
        return Err(FrameError::Malformed("T3 Code is a local-only source".into()));
    }
    serde_json::from_value(value).map_err(|e| FrameError::Malformed(e.to_string()))
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AssistantStatus {
    NeedsApproval,
    Replied,
    Failed,
    Interrupted,
    Working,
    Recent,
}

impl AssistantStatus {
    pub(super) fn rank(self) -> u8 {
        match self {
            Self::NeedsApproval => 0,
            Self::Replied | Self::Failed | Self::Interrupted => 1,
            Self::Working => 2,
            Self::Recent => 3,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantSession {
    pub agent: AssistantAgentId,
    pub session_id: String,
    pub title: String,
    /// Last path component of the project directory.
    pub project: String,
    pub status: AssistantStatus,
    /// An unread result shares this row with an active conversation.
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concurrent_work: Option<bool>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_activity_at_ms: i64,
    /// The finished turn the user has not seen. Sent back verbatim when the
    /// row is opened or marked viewed, so a newer turn is never cleared.
    pub unread_turn_id: Option<String>,
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_preview: Option<String>,
    pub pending_approvals: u32,
    pub can_jump: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantAgent {
    pub agent: AssistantAgentId,
    pub display_name: String,
    pub quota_provider: Option<QuotaProvider>,
    pub live: bool,
    /// Sessions with at least one pending approval.
    pub pending_sessions: u32,
    pub sessions: Vec<AssistantSession>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantSnapshot {
    /// Process-wide capture order assigned by the desktop runtime. Zero for unversioned snapshots.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub revision: u64,
    pub agents: Vec<AssistantAgent>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum JumpOutcome {
    /// Landed on the target session; the clicked turn was marked viewed.
    Confirmed,
    /// The jump ran but landing could not be proven. Unread is kept.
    Unconfirmed {
        reason: String,
    },
    /// Nothing to jump to. Nothing changed.
    Unavailable {
        reason: String,
    },
    Failed {
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_order_compares_time_then_id() {
        let order = |at, id: &str| TurnOrder {
            host_started_at_ms: at,
            turn_id: id.to_string(),
        };
        assert!(order(1, "z") < order(2, "a"));
        assert!(order(2, "a") < order(2, "b"));
        let (a, b, c) = (order(1, "b"), order(2, "a"), order(2, "c"));
        assert!(a < b && b < c && a < c);
    }

    /// Output of the timeline plugin's Codex hook (`hooks/codex/assistant.mjs`)
    /// for a prompt, its Stop, and SessionEnd. Keeps the two repos' wire
    /// formats from drifting apart unnoticed.
    #[test]
    fn parses_the_frames_the_codex_hook_emits() {
        let events: Vec<HostEvent> = include_str!("fixtures/codex-hook-frames.ndjson")
            .lines()
            .map(|line| parse_frame(line).unwrap())
            .collect();
        assert!(matches!(&events[0], HostEvent::SessionReported { open: true, title: Some(t), .. } if t == "T"));
        assert!(
            matches!(&events[1], HostEvent::TurnStarted { turn_order, .. } if turn_order.host_started_at_ms == 1_797_071_548_417)
        );
        assert!(matches!(
            &events[3],
            HostEvent::TurnFinished {
                outcome: TurnOutcome::Replied,
                reply_preview: None,
                ..
            }
        ));
        assert!(matches!(&events[4], HostEvent::SessionReported { open: false, .. }));
        assert_eq!(events.len(), 5);
    }

    /// Timeline's Codex Stop hook can also send a preview on the same v1 wire.
    #[test]
    fn parses_codex_stop_with_reply_preview() {
        let event = parse_frame(include_str!("fixtures/codex-stop-preview.ndjson")).unwrap();
        assert!(matches!(
            event,
            HostEvent::TurnFinished {
                outcome: TurnOutcome::Replied,
                reply_preview: Some(preview),
                ..
            } if preview == "Tests passed. All checks green."
        ));
    }

    #[test]
    fn parse_frame_accepts_v1_and_ignores_unknown_fields() {
        let line = r#"{"v":1,"type":"turnStarted","eventId":"e1","key":{"agent":"opencode","sessionId":"ses_1"},"turnOrder":{"hostStartedAtMs":10,"turnId":"t1"},"occurredAtMs":10,"future":true}"#;
        match parse_frame(line).unwrap() {
            HostEvent::TurnStarted { key, title, .. } => {
                assert_eq!(key.session_id, "ses_1");
                assert_eq!(title, None);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn parse_frame_rejects_other_versions_and_garbage() {
        let v2 = r#"{"v":2,"type":"turnStarted"}"#;
        assert_eq!(parse_frame(v2), Err(FrameError::UnsupportedVersion(Some(2))));
        assert_eq!(
            parse_frame(r#"{"type":"turnStarted"}"#),
            Err(FrameError::UnsupportedVersion(None))
        );
        assert!(matches!(parse_frame("{ nope"), Err(FrameError::Malformed(_))));
        assert!(matches!(
            parse_frame(r#"{"v":1,"type":"unknown"}"#),
            Err(FrameError::Malformed(_))
        ));
    }

    #[test]
    fn locator_round_trips_with_kind_tag() {
        let raw = r#"{"kind":"codexThread","threadId":"abc"}"#;
        let locator: SessionLocator = serde_json::from_str(raw).unwrap();
        assert_eq!(
            locator,
            SessionLocator::CodexThread {
                thread_id: "abc".to_string()
            }
        );
        assert_eq!(serde_json::to_string(&locator).unwrap(), raw);
    }

    #[test]
    fn codex_thread_ids_must_be_canonical_uuids() {
        assert!(is_codex_thread_id("019ef288-07c5-7000-8000-000000000000"));
        assert!(!is_codex_thread_id("019ef288"));
        assert!(!is_codex_thread_id("019ef288-07c5-7000-8000-00000000000/"));
        assert!(!is_codex_thread_id("------------------------------------"));
    }

    #[test]
    fn same_tmux_binding_ignores_heartbeat_timestamp() {
        let base = |pane: &str, pid: i32, bound_at_ms: i64| SessionLocator::TmuxPane {
            socket_path: Some("/tmp/sock".to_string()),
            pane_id: pane.to_string(),
            client_pid: pid,
            client_tty: None,
            host_bundle_id: None,
            host_pid: None,
            host_window_id: None,
            host_terminal_id: None,
            bound_at_ms,
        };
        assert!(base("%1", 42, 100).same_tmux_binding(&base("%1", 42, 999)));
        assert!(!base("%1", 42, 100).same_tmux_binding(&base("%2", 42, 100)));
        assert!(!base("%1", 42, 100).same_tmux_binding(&base("%1", 43, 100)));
        assert!(!base("%1", 42, 100).same_tmux_binding(&SessionLocator::None));
    }
}
