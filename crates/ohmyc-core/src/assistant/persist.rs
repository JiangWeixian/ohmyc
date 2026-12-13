//! `<ohmyc_home>/assistant-state.json`: what must outlive a restart — viewed
//! receipts and where the user left the panel. A missing or corrupt file
//! loads as empty.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::store::ViewedReceipt;
use crate::error::ApiError;

const MAX_RECEIPTS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PanelAnchor {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedState {
    #[serde(default)]
    pub viewed: Vec<ViewedReceipt>,
    #[serde(default)]
    pub anchor: Option<PanelAnchor>,
}

pub fn state_path() -> Result<PathBuf, ApiError> {
    Ok(crate::store::base_dir()?.join("assistant-state.json"))
}

pub fn load_at(path: &Path) -> PersistedState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Write through a temp file and rename, so a crash never leaves half a file.
pub fn save_at(path: &Path, state: &PersistedState) -> Result<(), ApiError> {
    let mut state = state.clone();
    state
        .viewed
        .sort_by_key(|receipt| std::cmp::Reverse(receipt.viewed_at_ms));
    state.viewed.truncate(MAX_RECEIPTS);
    let raw = serde_json::to_string_pretty(&state)
        .map_err(|e| ApiError::Internal(format!("serialize assistant state: {e}")))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| ApiError::Io(format!("create {}: {e}", parent.display())))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, raw).map_err(|e| ApiError::Io(format!("write {}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, path).map_err(|e| ApiError::Io(format!("rename to {}: {e}", path.display())))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::{AssistantAgentId, SessionKey, TurnOrder};

    fn receipt(n: i64) -> ViewedReceipt {
        ViewedReceipt {
            key: SessionKey {
                agent: AssistantAgentId::Codex,
                session_id: format!("s{n}"),
            },
            order: TurnOrder {
                host_started_at_ms: n,
                turn_id: format!("t{n}"),
            },
            viewed_at_ms: n,
        }
    }

    #[test]
    fn round_trips_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assistant-state.json");
        let state = PersistedState {
            viewed: vec![receipt(1)],
            anchor: Some(PanelAnchor { x: 16.0, y: 240.0 }),
        };
        save_at(&path, &state).unwrap();
        assert_eq!(load_at(&path), state);
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn missing_or_corrupt_file_loads_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assistant-state.json");
        assert_eq!(load_at(&path), PersistedState::default());
        std::fs::write(&path, "{ nope").unwrap();
        assert_eq!(load_at(&path), PersistedState::default());
    }

    #[test]
    fn keeps_only_the_newest_receipts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assistant-state.json");
        let state = PersistedState {
            viewed: (0..(MAX_RECEIPTS as i64 + 10)).map(receipt).collect(),
            anchor: None,
        };
        save_at(&path, &state).unwrap();
        let loaded = load_at(&path);
        assert_eq!(loaded.viewed.len(), MAX_RECEIPTS);
        assert!(loaded.viewed.iter().all(|r| r.viewed_at_ms >= 10));
    }
}
