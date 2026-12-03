use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::types::Marketplace;
use crate::error::ApiError;

/// Read `<plugins_dir>/known_marketplaces.json`. Missing or malformed file
/// → empty list.
pub fn list_marketplaces(plugins_dir: &Path) -> Result<Vec<Marketplace>, ApiError> {
    let path = plugins_dir.join("known_marketplaces.json");
    let raw = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(ApiError::Io(format!("read {}: {e}", path.display()))),
    };
    let map: BTreeMap<String, Value> = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return Ok(Vec::new()),
    };
    let mut out: Vec<Marketplace> = Vec::with_capacity(map.len());
    for (id, info) in map {
        let Some(obj) = info.as_object() else { continue };
        let mut merged = obj.clone();
        merged.insert("id".to_string(), Value::String(id));
        if let Ok(m) = serde_json::from_value::<Marketplace>(Value::Object(merged)) {
            out.push(m);
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// Look up a single marketplace by id. Returns `Ok(None)` when missing.
pub fn get_marketplace(plugins_dir: &Path, id: &str) -> Result<Option<Marketplace>, ApiError> {
    let all = list_marketplaces(plugins_dir)?;
    Ok(all.into_iter().find(|m| m.id == id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_marketplaces_returns_empty_when_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let m = list_marketplaces(dir.path()).unwrap();
        assert!(m.is_empty());
    }

    #[test]
    fn list_marketplaces_parses_known_entries() {
        let dir = tempfile::tempdir().unwrap();
        let raw = serde_json::json!({
            "my-market": {
                "source": { "source": "git", "url": "https://github.com/test/repo" },
                "installLocation": "/tmp/market",
                "lastUpdated": "2026-01-01",
                "autoUpdate": true
            }
        });
        std::fs::write(dir.path().join("known_marketplaces.json"), raw.to_string()).unwrap();
        let m = list_marketplaces(dir.path()).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].id, "my-market");
        assert_eq!(m[0].source.url.as_deref(), Some("https://github.com/test/repo"));
        assert_eq!(m[0].auto_update, Some(true));
    }

    #[test]
    fn list_marketplaces_sorts_by_id() {
        let dir = tempfile::tempdir().unwrap();
        let raw = serde_json::json!({
            "zebra": { "source": { "source": "git" }, "installLocation": "/z" },
            "alpha": { "source": { "source": "git" }, "installLocation": "/a" }
        });
        std::fs::write(dir.path().join("known_marketplaces.json"), raw.to_string()).unwrap();
        let m = list_marketplaces(dir.path()).unwrap();
        assert_eq!(m[0].id, "alpha");
        assert_eq!(m[1].id, "zebra");
    }

    #[test]
    fn get_marketplace_returns_by_id_or_none() {
        let dir = tempfile::tempdir().unwrap();
        let raw = serde_json::json!({
            "test": { "source": { "source": "git", "url": "https://test.com" }, "installLocation": "/t" }
        });
        std::fs::write(dir.path().join("known_marketplaces.json"), raw.to_string()).unwrap();
        let found = get_marketplace(dir.path(), "test").unwrap().unwrap();
        assert_eq!(found.source.url.as_deref(), Some("https://test.com"));
        assert!(get_marketplace(dir.path(), "nope").unwrap().is_none());
    }
}
