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

// A session ID and a turn ID are both strings on the wire. Keep them
// distinct at the command boundary, including when a turn is mandatory.
#[derive(serde::Deserialize)]
#[serde(transparent)]
pub struct SessionId(String);

impl SessionId {
    fn dispatch<T, R>(self, agent: AssistantAgentId, turn: T, action: impl FnOnce(&SessionKey, T) -> R) -> R {
        action(
            &SessionKey {
                agent,
                session_id: self.0,
            },
            turn,
        )
    }
}

/// Jump to the session. Runs tmux and waits on app activation, so it stays
/// off the main thread.
#[tauri::command]
pub async fn assistant_open_session(
    app: AppHandle,
    agent: AssistantAgentId,
    session_id: SessionId,
    expected_turn_id: Option<String>,
) -> Result<JumpOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        session_id.dispatch(agent, expected_turn_id.as_deref(), |key, turn| {
            assistant::open_session(&app, key, turn)
        })
    })
    .await
    .map_err(|e| format!("assistant jump task failed: {e}"))
}

#[tauri::command]
pub fn assistant_mark_viewed(app: AppHandle, agent: AssistantAgentId, session_id: SessionId, turn_id: String) -> bool {
    session_id.dispatch(agent, &turn_id, |key, turn| assistant::mark_viewed(&app, key, turn))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwards_the_selected_session_and_clicked_turn_to_the_receiver() {
        let session: SessionId = serde_json::from_str(r#""session-b""#).unwrap();
        session.dispatch(AssistantAgentId::Codex, "turn-2", |key, turn| {
            assert_eq!(key.agent, AssistantAgentId::Codex);
            assert_eq!(key.session_id, "session-b");
            assert_eq!(turn, "turn-2");
        });
    }
}
