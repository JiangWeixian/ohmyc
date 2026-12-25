use rusqlite::{Connection, OptionalExtension};

use super::events::row_to_session;
use super::types::{SessionDetail, SessionSkill, SessionTool, TimelineStatus};
use super::usage;
use crate::error::ApiError;

pub fn session(conn: &Connection, session_id: &str) -> Result<Option<SessionDetail>, ApiError> {
    let row = conn
        .query_row(
            "SELECT session_id, project, agent_name, started_at, ended_at, duration_ms, \
                    turns, tokens_input, tokens_output, tokens_cached, summary, summary_source, \
                    transcript_path, last_offset, ingested_at, model \
             FROM sessions WHERE session_id = ?",
            [session_id],
            row_to_session,
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => ApiError::NotFound {
                kind: "session",
                name: session_id.to_string(),
            },
            other => ApiError::Internal(format!("session query: {other}")),
        });

    let session = match row {
        Ok(s) => s,
        Err(ApiError::NotFound { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };

    let mut tool_stmt = conn
        .prepare("SELECT session_id, tool_name, call_count FROM session_tools WHERE session_id = ?")
        .map_err(|e| ApiError::Internal(format!("prepare tools: {e}")))?;
    let tools: Vec<SessionTool> = tool_stmt
        .query_map([session_id], |row| {
            Ok(SessionTool {
                session_id: row.get(0)?,
                tool_name: row.get(1)?,
                call_count: row.get(2)?,
            })
        })
        .map_err(|e| ApiError::Internal(format!("query tools: {e}")))?
        .collect::<Result<_, _>>()
        .map_err(|e| ApiError::Internal(format!("collect tools: {e}")))?;

    let mut skill_stmt = conn
        .prepare("SELECT session_id, skill_name FROM session_skills WHERE session_id = ?")
        .map_err(|e| ApiError::Internal(format!("prepare skills: {e}")))?;
    let skills: Vec<SessionSkill> = skill_stmt
        .query_map([session_id], |row| {
            Ok(SessionSkill {
                session_id: row.get(0)?,
                skill_name: row.get(1)?,
            })
        })
        .map_err(|e| ApiError::Internal(format!("query skills: {e}")))?
        .collect::<Result<_, _>>()
        .map_err(|e| ApiError::Internal(format!("collect skills: {e}")))?;

    Ok(Some(SessionDetail { session, tools, skills }))
}
pub fn projects(conn: &Connection) -> Result<Vec<String>, ApiError> {
    let mut stmt = conn
        .prepare("SELECT DISTINCT project FROM sessions WHERE TRIM(project) <> '' ORDER BY project")
        .map_err(|e| ApiError::Internal(format!("prepare projects: {e}")))?;
    let rows: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| ApiError::Internal(format!("query projects: {e}")))?
        .collect::<Result<_, _>>()
        .map_err(|e| ApiError::Internal(format!("collect projects: {e}")))?;
    Ok(rows)
}

pub fn years(conn: &Connection) -> Result<Vec<i64>, ApiError> {
    if usage::has_table(conn, "token_usage_events")? {
        let mut stmt = conn.prepare("SELECT CAST(strftime('%Y',started_at/1000,'unixepoch') AS INTEGER) AS year FROM sessions UNION SELECT CAST(strftime('%Y',e.occurred_at/1000,'unixepoch','localtime') AS INTEGER) FROM token_usage_events e JOIN sessions s ON s.session_id=e.session_id AND COALESCE(s.agent_name,'unknown')=e.source ORDER BY year").map_err(|e| ApiError::Internal(e.to_string()))?;
        return stmt
            .query_map([], |r| r.get(0))
            .map_err(|e| ApiError::Internal(e.to_string()))?
            .collect::<Result<Vec<i64>, _>>()
            .map_err(|e| ApiError::Internal(e.to_string()));
    }
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT CAST(strftime('%Y', started_at / 1000, 'unixepoch') AS INTEGER) AS year \
             FROM sessions ORDER BY year",
        )
        .map_err(|e| ApiError::Internal(format!("prepare years: {e}")))?;
    let rows: Vec<i64> = stmt
        .query_map([], |row| row.get::<_, i64>(0))
        .map_err(|e| ApiError::Internal(format!("query years: {e}")))?
        .collect::<Result<_, _>>()
        .map_err(|e| ApiError::Internal(format!("collect years: {e}")))?;
    Ok(rows)
}

pub fn status(conn: &Connection) -> Result<TimelineStatus, ApiError> {
    let session_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
        .map_err(|e| ApiError::Internal(format!("status count: {e}")))?;

    let last_sync_at: Option<i64> = conn
        .query_row(
            "SELECT value FROM meta WHERE key IN ('last_sync_at', 'last_full_backfill_at')
             ORDER BY CAST(value AS INTEGER) DESC LIMIT 1",
            [],
            |row| {
                let v: String = row.get(0)?;
                Ok(v.parse::<i64>().ok())
            },
        )
        .optional()
        .map_err(|e| ApiError::Internal(format!("status meta: {e}")))?
        .flatten();

    Ok(TimelineStatus {
        usage_mode: "events".into(),
        usage_incomplete: usage::incomplete(conn)?,
        session_count,
        last_sync_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::test_db::{date_ms, empty_db, insert_session, insert_skill, insert_tool, set_meta};

    #[test]
    fn session_returns_row_with_tools_and_skills() {
        let conn = empty_db();
        insert_session(&conn, "s1", "proj-a", date_ms("2026-01-01"), 5, 100, 50, 25);
        insert_tool(&conn, "s1", "Read", 3);
        insert_tool(&conn, "s1", "Bash", 1);
        insert_skill(&conn, "s1", "investigate");

        let detail = session(&conn, "s1").unwrap().expect("session present");
        assert_eq!(detail.session.session_id, "s1");
        assert_eq!(detail.tools.len(), 2);
        assert!(detail.tools.iter().any(|t| t.tool_name == "Read" && t.call_count == 3));
        assert_eq!(detail.skills.len(), 1);
        assert_eq!(detail.skills[0].skill_name, "investigate");
    }

    #[test]
    fn session_returns_none_when_id_absent() {
        let conn = empty_db();
        assert!(session(&conn, "nope").unwrap().is_none());
    }

    #[test]
    fn projects_returns_distinct_sorted() {
        let conn = empty_db();
        insert_session(&conn, "s0", "", date_ms("2026-01-01"), 1, 0, 0, 0);
        insert_session(&conn, "s4", "   ", date_ms("2026-01-01"), 1, 0, 0, 0);
        insert_session(&conn, "s1", "z-proj", date_ms("2026-01-01"), 1, 0, 0, 0);
        insert_session(&conn, "s2", "a-proj", date_ms("2026-01-02"), 1, 0, 0, 0);
        insert_session(&conn, "s3", "a-proj", date_ms("2026-01-03"), 1, 0, 0, 0);
        let ps = projects(&conn).unwrap();
        assert_eq!(ps, vec!["a-proj", "z-proj"]);
    }

    #[test]
    fn years_returns_distinct_ascending() {
        let conn = empty_db();
        insert_session(&conn, "s1", "p", date_ms("2024-06-01"), 1, 0, 0, 0);
        insert_session(&conn, "s2", "p", date_ms("2026-01-01"), 1, 0, 0, 0);
        insert_session(&conn, "s3", "p", date_ms("2025-12-31"), 1, 0, 0, 0);
        let ys = years(&conn).unwrap();
        assert_eq!(ys, vec![2024, 2025, 2026]);
    }

    #[test]
    fn status_reports_count_and_meta_last_sync() {
        let conn = empty_db();
        insert_session(&conn, "s1", "p", date_ms("2026-01-01"), 1, 0, 0, 0);
        insert_session(&conn, "s2", "p", date_ms("2026-01-02"), 1, 0, 0, 0);
        set_meta(&conn, "last_sync_at", "1700000000000");
        let s = status(&conn).unwrap();
        assert_eq!(s.session_count, 2);
        assert_eq!(s.last_sync_at, Some(1_700_000_000_000));
    }

    #[test]
    fn status_uses_latest_sync_across_old_and_new_clients() {
        let conn = empty_db();
        set_meta(&conn, "last_full_backfill_at", "1700000000000");
        assert_eq!(status(&conn).unwrap().last_sync_at, Some(1_700_000_000_000));
        set_meta(&conn, "last_sync_at", "1700000000001");
        assert_eq!(status(&conn).unwrap().last_sync_at, Some(1_700_000_000_001));
        set_meta(&conn, "last_full_backfill_at", "1700000000002");
        assert_eq!(status(&conn).unwrap().last_sync_at, Some(1_700_000_000_002));
    }

    #[test]
    fn status_returns_none_when_meta_missing() {
        let conn = empty_db();
        let s = status(&conn).unwrap();
        assert_eq!(s.session_count, 0);
        assert_eq!(s.last_sync_at, None);
    }
}
