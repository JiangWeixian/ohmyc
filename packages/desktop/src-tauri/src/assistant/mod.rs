//! Desktop assistant panel: a floating rail that shows which agent sessions
//! need attention and jumps back to them. macOS only; elsewhere the commands
//! exist but report the feature as unsupported.

pub mod codex_jump;
pub mod geometry;
pub mod jump;

#[cfg(unix)]
pub mod ingest;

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

use serde::Serialize;

pub const ASSISTANT_CHANGED_EVENT: &str = "assistant:changed";
pub const ASSISTANT_WINDOW_LABEL: &str = "assistant";

/// How the panel is currently laid out, for the web layer.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantLayout {
    pub expanded: bool,
    /// The queue sits left of the rail because the right side has no room.
    pub mirrored: bool,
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
