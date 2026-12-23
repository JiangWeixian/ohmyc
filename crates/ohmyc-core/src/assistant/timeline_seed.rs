//! Reads recent sessions from `timeline.db` as panel history. Strictly
//! read-only: the Timeline plugin owns that file.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use super::mapping::AssistantAgentId;
use super::store::SeedRow;
use super::types::SessionKey;
use crate::error::ApiError;

/// Sessions loaded per agent. Timeline holds thousands; the panel shows the
/// recent few.
pub const SEED_SESSIONS_PER_AGENT: u32 = 10;

pub fn read_seed_rows(db_path: &Path, per_agent: u32) -> Result<Vec<SeedRow>, ApiError> {
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| ApiError::Io(format!("open timeline db read-only: {e}")))?;
    seed_rows(&conn, per_agent)
}

fn seed_rows(conn: &Connection, per_agent: u32) -> Result<Vec<SeedRow>, ApiError> {
    let error = |e: rusqlite::Error| ApiError::Internal(format!("read timeline seed: {e}"));
    let mut statement = conn
        .prepare(
            "SELECT agent_name, session_id, project, summary, ended_at FROM (
               SELECT agent_name, session_id, project, summary, ended_at,
                      ROW_NUMBER() OVER (PARTITION BY agent_name ORDER BY ended_at DESC, session_id) AS n
               FROM sessions WHERE agent_name IS NOT NULL
             ) WHERE n <= ?1",
        )
        .map_err(error)?;
    let rows = statement
        .query_map([per_agent], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .map_err(error)?;
    let mut seeds = Vec::new();
    for row in rows {
        let (agent_name, session_id, project, summary, ended_at_ms) = row.map_err(error)?;
        // Names this build does not map are skipped, not guessed.
        let Some(agent) = AssistantAgentId::from_timeline_name(Some(&agent_name)) else {
            continue;
        };
        seeds.push(SeedRow {
            key: SessionKey { agent, session_id },
            title: summary.unwrap_or_default(),
            project,
            ended_at_ms,
        });
    }
    Ok(seeds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::test_db;

    fn insert(conn: &Connection, id: &str, agent: Option<&str>, ended_at: i64) {
        conn.execute(
            "INSERT INTO sessions (session_id, project, agent_name, started_at, ended_at, duration_ms, turns,
               summary, summary_source, transcript_path, last_offset, ingested_at)
             VALUES (?1, '/work/app', ?2, 0, ?3, 0, 1, ?1, 'x', '/t', 0, 0)",
            rusqlite::params![id, agent, ended_at],
        )
        .unwrap();
    }

    #[test]
    fn caps_per_agent_and_skips_null_and_unknown_agents() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(test_db::SCHEMA_SQL).unwrap();
        for i in 0..25 {
            insert(&conn, &format!("ses_{i:02}"), Some("opencode"), i);
        }
        insert(&conn, "019ef288-07c5-7000-8000-000000000000", Some("codex"), 5);
        insert(&conn, "orphan", None, 99);
        insert(&conn, "mystery:1", Some("mystery"), 99);

        let seeds = seed_rows(&conn, 10).unwrap();
        let opencode: Vec<&SeedRow> = seeds
            .iter()
            .filter(|s| s.key.agent == AssistantAgentId::Opencode)
            .collect();
        assert_eq!(opencode.len(), 10);
        assert!(opencode.iter().all(|s| s.ended_at_ms >= 15), "newest ten only");
        assert_eq!(seeds.len(), 11);
        assert!(seeds.iter().any(|s| s.key.agent == AssistantAgentId::Codex));
    }

    #[test]
    fn read_only_open_fails_cleanly_when_missing() {
        assert!(read_seed_rows(Path::new("/nonexistent/timeline.db"), 10).is_err());
    }
}
