//! Desktop assistant panel: a floating Mini that shows which agent sessions
//! need attention and jumps back to them. macOS only; elsewhere the commands
//! exist but report the feature as unsupported.

pub mod codex_jump;
pub mod geometry;
pub mod jump;

#[cfg(unix)]
pub mod ingest;

#[cfg(target_os = "macos")]
mod antigravity;
#[cfg(target_os = "macos")]
mod claude_presence;
#[cfg(target_os = "macos")]
mod ghostty;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod runtime;
#[cfg(target_os = "macos")]
pub use runtime::*;

#[cfg(not(target_os = "macos"))]
mod unsupported;
#[cfg(not(target_os = "macos"))]
pub use unsupported::*;

use serde::{Deserialize, Serialize};

pub const ASSISTANT_CHANGED_EVENT: &str = "assistant:changed";
pub const ASSISTANT_WINDOW_LABEL: &str = "assistant";

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AssistantSurface {
    Mini,
    Stack,
    HoverRail,
    Rail,
    List,
    Panel,
}

/// How the panel is currently laid out, for the web layer.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantLayout {
    /// Only explicit expansion takes keyboard focus.
    pub expanded: bool,
    /// The adjacent content opens to the left of Mini.
    pub mirrored: bool,
    /// Distance from the window top to Mini in logical pixels.
    pub mini_top: f64,
    /// Visible rect in the fixed webview. Omitted when the webview follows the window size.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, inline))]
    pub viewport: Option<AssistantViewport>,
    /// The normal interactive surface within a window enlarged for key feedback.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, inline))]
    pub content: Option<AssistantViewport>,
    /// A non-interactive region below Mini (above it at the lower screen edge).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, inline))]
    pub keys: Option<AssistantViewport>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AssistantViewport {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tauri refuses `listen` from a window no capability names; the panel
    /// would then silently fall back to interval refetches.
    #[test]
    fn the_panel_window_may_subscribe_to_events() {
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../../capabilities/assistant.json")).unwrap();
        let has = |field: &str, value: &str| {
            capability[field]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item == value))
        };
        assert!(has("windows", ASSISTANT_WINDOW_LABEL));
        assert!(has("permissions", "core:event:allow-listen"));
        assert!(has("permissions", "core:event:allow-unlisten"));
    }
}
