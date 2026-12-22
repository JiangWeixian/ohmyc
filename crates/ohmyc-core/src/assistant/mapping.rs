//! Agents the assistant panel knows about, and how each one maps onto
//! Timeline rows and quota providers. The two are separate namespaces:
//! Timeline's `agent_name` is free text and quota is per subscription, so
//! this table is the only place the join is defined.

use serde::{Deserialize, Serialize};

use crate::quota::types::QuotaProvider;

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssistantAgentId {
    Codex,
    Opencode,
    Claude,
    Cursor,
    Grok,
    Glm,
    Antigravity,
    Gemini,
    Kimi,
    T3Code,
}

#[derive(Debug, Clone, Copy)]
pub struct AgentSpec {
    pub id: AssistantAgentId,
    pub display_name: &'static str,
    /// `sessions.agent_name` value in `timeline.db`; `None` when Timeline
    /// does not ingest this agent.
    pub timeline_agent_name: Option<&'static str>,
    pub quota: Option<QuotaProvider>,
    /// Live hosts always get a rail slot, whatever their quota state.
    pub live: bool,
}

/// Rail order. Live hosts first.
pub const AGENT_SPECS: [AgentSpec; 10] = [
    spec(
        AssistantAgentId::Codex,
        "Codex",
        Some("codex"),
        QuotaProvider::Codex,
        true,
    ),
    spec(
        AssistantAgentId::Opencode,
        "OpenCode",
        Some("opencode"),
        QuotaProvider::OpenCodeGo,
        true,
    ),
    spec(
        AssistantAgentId::Claude,
        "Claude",
        Some("claude"),
        QuotaProvider::Claude,
        false,
    ),
    spec(
        AssistantAgentId::Cursor,
        "Cursor",
        Some("cursor"),
        QuotaProvider::Cursor,
        false,
    ),
    spec(AssistantAgentId::Grok, "Grok", Some("grok"), QuotaProvider::Grok, false),
    spec(AssistantAgentId::Glm, "GLM", Some("zcode"), QuotaProvider::Glm, false),
    spec(
        AssistantAgentId::Antigravity,
        "Antigravity",
        Some("antigravity"),
        QuotaProvider::Antigravity,
        false,
    ),
    spec(AssistantAgentId::Gemini, "Gemini", None, QuotaProvider::Gemini, false),
    spec(AssistantAgentId::Kimi, "Kimi", None, QuotaProvider::Kimi, false),
    AgentSpec {
        id: AssistantAgentId::T3Code,
        display_name: "T3 Code",
        timeline_agent_name: None,
        quota: None,
        live: false,
    },
];

const fn spec(
    id: AssistantAgentId,
    display_name: &'static str,
    timeline_agent_name: Option<&'static str>,
    quota: QuotaProvider,
    live: bool,
) -> AgentSpec {
    AgentSpec {
        id,
        display_name,
        timeline_agent_name,
        quota: Some(quota),
        live,
    }
}

impl AssistantAgentId {
    pub fn spec(self) -> &'static AgentSpec {
        match self {
            Self::Codex => &AGENT_SPECS[0],
            Self::Opencode => &AGENT_SPECS[1],
            Self::Claude => &AGENT_SPECS[2],
            Self::Cursor => &AGENT_SPECS[3],
            Self::Grok => &AGENT_SPECS[4],
            Self::Glm => &AGENT_SPECS[5],
            Self::Antigravity => &AGENT_SPECS[6],
            Self::Gemini => &AGENT_SPECS[7],
            Self::Kimi => &AGENT_SPECS[8],
            Self::T3Code => &AGENT_SPECS[9],
        }
    }

    /// Unknown and null names return `None`; callers skip those rows.
    pub fn from_timeline_name(name: Option<&str>) -> Option<Self> {
        let name = name?;
        AGENT_SPECS
            .iter()
            .find(|spec| spec.timeline_agent_name == Some(name))
            .map(|spec| spec.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_has_exactly_one_spec() {
        for spec in &AGENT_SPECS {
            assert_eq!(AGENT_SPECS.iter().filter(|other| other.id == spec.id).count(), 1);
            assert_eq!(spec.id.spec().id, spec.id);
            assert_eq!(spec.id.spec().display_name, spec.display_name);
        }
    }

    #[test]
    fn timeline_names_map_and_unknown_is_ignored() {
        assert_eq!(
            AssistantAgentId::from_timeline_name(Some("zcode")),
            Some(AssistantAgentId::Glm)
        );
        assert_eq!(
            AssistantAgentId::from_timeline_name(Some("opencode")),
            Some(AssistantAgentId::Opencode)
        );
        assert_eq!(AssistantAgentId::from_timeline_name(Some("mystery")), None);
        assert_eq!(AssistantAgentId::from_timeline_name(None), None);
    }

    #[test]
    fn opencode_binds_the_opencode_go_quota() {
        assert_eq!(AssistantAgentId::Opencode.spec().quota, Some(QuotaProvider::OpenCodeGo));
        assert!(AssistantAgentId::Opencode.spec().live);
    }
}
