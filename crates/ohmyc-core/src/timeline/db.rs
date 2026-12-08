use std::path::PathBuf;

use rusqlite::Connection;

use crate::error::ApiError;

const ENV_HOME: &str = "OHMYC_HOME";
const DB_FILENAME: &str = "timeline.db";
/// Returns the SQLite path used by the dashboard plugin and read by this crate.
///
/// Lookup order, matching `packages/timeline/src/db.ts::getDefaultDbPath`:
/// 1. `$OHMYC_HOME/timeline.db` if `OHMYC_HOME` is set and non-empty
/// 2. `$HOME/.config/ohmyc/timeline.db`
pub fn default_db_path() -> Result<PathBuf, ApiError> {
    if let Ok(home) = std::env::var(ENV_HOME) {
        if !home.is_empty() {
            return Ok(PathBuf::from(home).join(DB_FILENAME));
        }
    }
    let user_home = dirs::home_dir().ok_or_else(|| ApiError::Internal("could not determine home dir".to_string()))?;
    Ok(user_home.join(".config").join("ohmyc").join(DB_FILENAME))
}
/// Open the timeline database at the given path. Returns an `Io` error if the
/// file does not exist (we never create it — the dashboard plugin owns
/// schema + session writes).
pub fn open_db(path: &std::path::Path) -> Result<Connection, ApiError> {
    if !path.exists() {
        return Err(ApiError::Io(format!("timeline db not found at {}", path.display())));
    }
    let conn = Connection::open(path).map_err(|e| ApiError::Internal(format!("open db: {e}")))?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| ApiError::Internal(format!("set wal: {e}")))?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::test_db;

    #[test]
    fn default_db_path_honors_ohmyc_home_env() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev = std::env::var(ENV_HOME).ok();
        std::env::set_var(ENV_HOME, "/tmp/fake-ohmyc");
        let path = default_db_path().unwrap();
        assert_eq!(path, PathBuf::from("/tmp/fake-ohmyc/timeline.db"));
        match prev {
            Some(v) => std::env::set_var(ENV_HOME, v),
            None => std::env::remove_var(ENV_HOME),
        }
    }

    #[test]
    fn default_db_path_falls_back_to_config_dir() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev = std::env::var(ENV_HOME).ok();
        std::env::remove_var(ENV_HOME);
        let path = default_db_path().unwrap();
        assert!(path.ends_with(".config/ohmyc/timeline.db"));
        match prev {
            Some(v) => std::env::set_var(ENV_HOME, v),
            None => std::env::remove_var(ENV_HOME),
        }
    }

    use std::sync::Mutex;
    static ENV_LOCK: &Mutex<()> = &crate::OHMYC_HOME_ENV_LOCK;

    #[test]
    fn open_db_creates_a_readable_connection() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("timeline.db");
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.execute_batch(test_db::SCHEMA_SQL).unwrap();
        }
        let conn = open_db(&db_path).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn open_db_errors_when_path_does_not_exist() {
        let err = open_db(std::path::Path::new("/nonexistent/path/timeline.db")).unwrap_err();
        match err {
            ApiError::Io(_) => {}
            other => panic!("expected Io error, got {other:?}"),
        }
    }
}
