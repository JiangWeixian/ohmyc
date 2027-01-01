use super::*;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum TimelineAction {
    Check,
    Manage { identity: String },
    KeepManual { identity: String },
    Stop,
    Retry,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum TimelineState {
    Configured,
    Eligible,
    Manual,
    Waiting,
    Installed,
    Active,
    Paused,
    Restore,
    Unavailable,
}

#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TimelineInstallation {
    pub host: TimelineHost,
    pub state: TimelineState,
    pub managed: bool,
    pub pinned: bool,
    pub identity: Option<String>,
    pub path: Option<String>,
    pub current: Option<String>,
    pub target: Option<String>,
    pub message: String,
}
