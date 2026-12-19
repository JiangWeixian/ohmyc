//! Tauri command wrappers for the desktop assistant panel.

use ohmyc_core::assistant::{AssistantAgentId, AssistantSnapshot, JumpOutcome, SessionKey};
use tauri::AppHandle;

use crate::assistant::{self, AssistantLayout, AssistantSurface};

#[tauri::command]
pub fn assistant_snapshot(app: AppHandle) -> AssistantSnapshot {
    assistant::snapshot(&app)
}

#[tauri::command]
pub fn assistant_set_layout(app: AppHandle, surface: AssistantSurface, rows: u32) -> AssistantLayout {
    assistant::set_layout(&app, surface, rows)
}

#[tauri::command]
pub fn assistant_start_drag(app: AppHandle) {
    assistant::start_drag(&app);
}

/// Jump to the session. Runs tmux and waits on app activation, so it stays
/// off the main thread.
#[tauri::command]
pub async fn assistant_open_session(
    app: AppHandle,
    agent: AssistantAgentId,
    session_id: String,
    expected_turn_id: Option<String>,
) -> Result<JumpOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        assistant::open_session(&app, &SessionKey { agent, session_id }, expected_turn_id.as_deref())
    })
    .await
    .map_err(|e| format!("assistant jump task failed: {e}"))
}

#[tauri::command]
pub fn assistant_mark_viewed(app: AppHandle, agent: AssistantAgentId, session_id: String, turn_id: String) -> bool {
    assistant::mark_viewed(&app, &SessionKey { agent, session_id }, &turn_id)
}
