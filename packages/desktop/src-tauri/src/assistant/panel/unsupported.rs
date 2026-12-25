//! Non-macOS builds: the panel does not exist. Every entry point is a no-op
//! so callers need no platform checks.

use ohmyc_core::assistant::{AssistantSnapshot, JumpOutcome, SessionKey};
use ohmyc_core::settings::ResolvedSettings;
use tauri::AppHandle;

use crate::assistant::{AssistantLayout, AssistantSurface};

#[derive(Default)]
pub struct AssistantRuntime {}

pub fn apply_enabled(_app: &AppHandle, _enabled: bool) {}

pub fn refresh_settings(_app: &AppHandle, _resolved: &ResolvedSettings) {}

pub fn snapshot(_app: &AppHandle) -> AssistantSnapshot {
    AssistantSnapshot {
        revision: 0,
        agents: Vec::new(),
    }
}

pub fn set_layout(_app: &AppHandle, _surface: AssistantSurface, _rows: u32) -> AssistantLayout {
    AssistantLayout::default()
}

pub fn open_session(_app: &AppHandle, _key: &SessionKey, _expected_turn_id: Option<&str>) -> JumpOutcome {
    JumpOutcome::Unavailable {
        reason: "The assistant panel is only available on macOS".to_string(),
    }
}

pub fn mark_viewed(_app: &AppHandle, _key: &SessionKey, _turn_id: &str) -> bool {
    false
}

pub fn start_drag(_app: &AppHandle) {}
