use serde::Serialize;

use crate::error::ApiError;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HeatmapPoint {
    pub date: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub value: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename_all = "snake_case"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Sessions,
    EventSessions,
    Turns,
    Tokens,
}

impl Metric {
    pub fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "sessions" => Ok(Self::Sessions),
            "event_sessions" => Ok(Self::EventSessions),
            "turns" => Ok(Self::Turns),
            "tokens" => Ok(Self::Tokens),
            other => Err(ApiError::InvalidInput(format!(
                "metric must be one of sessions|event_sessions|turns|tokens, got '{other}'"
            ))),
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SessionRow {
    pub session_id: String,
    pub project: String,
    pub agent_name: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_at: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub ended_at: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub duration_ms: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub turns: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub tokens_input: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub tokens_output: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub tokens_cached: i64,
    pub summary: Option<String>,
    pub summary_source: String,
    pub transcript_path: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_offset: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub ingested_at: i64,
    pub model: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SessionTool {
    pub session_id: String,
    pub tool_name: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub call_count: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SessionSkill {
    pub session_id: String,
    pub skill_name: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SkillUsagePoint {
    pub week: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub uses: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SkillUsage {
    pub name: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub uses: i64,
    pub weekly: Vec<SkillUsagePoint>,
    /// Start of the most recent session that used the skill, in epoch milliseconds.
    #[serde(rename = "lastUsedAt")]
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub last_used_at: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SessionDetail {
    #[serde(flatten)]
    pub session: SessionRow,
    pub tools: Vec<SessionTool>,
    pub skills: Vec<SessionSkill>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProjectGroup {
    pub project: String,
    pub sessions: Vec<SessionRow>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub session_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub turn_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub token_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub tool_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub skill_count: i64,
    pub agents: Vec<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DayEvents {
    pub day: String,
    pub project_groups: Vec<ProjectGroup>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub session_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub turn_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub token_count: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EventsResult {
    pub days: Vec<DayEvents>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub next_cursor: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TimelineStatus {
    pub usage_mode: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub usage_incomplete: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub session_count: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub last_sync_at: Option<i64>,
}

/// Independent session counts and token totals with legacy fallback in a half-open range.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TimelineSummary {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub sessions: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub tokens: i64,
}
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct HeatmapQuery {
    pub from: String, // YYYY-MM-DD
    pub to: String,
    pub metric: Metric,
    pub project: Option<String>,
}
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct EventsQuery {
    pub from: Option<String>, // YYYY-MM-DD
    pub to: Option<String>,
    pub project: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_parses_known_values() {
        assert_eq!(Metric::parse("sessions").unwrap(), Metric::Sessions);
        assert_eq!(Metric::parse("turns").unwrap(), Metric::Turns);
        assert_eq!(Metric::parse("tokens").unwrap(), Metric::Tokens);
    }

    #[test]
    fn metric_rejects_unknown_value() {
        let err = Metric::parse("bogus").unwrap_err();
        match err {
            ApiError::InvalidInput(msg) => assert!(msg.contains("bogus")),
            other => panic!("expected InvalidInput, got {other:?}"),
        }
    }
}
