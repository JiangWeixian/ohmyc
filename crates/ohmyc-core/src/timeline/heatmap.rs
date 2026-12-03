use rusqlite::{params_from_iter, Connection};

use super::dates::{date_to_utc_ms, generate_date_range, parse_ymd, MS_PER_DAY};
use super::types::{HeatmapPoint, HeatmapQuery, Metric, TimelineSummary};
use super::usage;
use crate::error::ApiError;

pub fn summary(conn: &Connection, from_ms: i64, to_ms: i64) -> Result<TimelineSummary, ApiError> {
    if from_ms >= to_ms {
        return Err(ApiError::InvalidInput("summary requires from < to".into()));
    }
    Ok(TimelineSummary {
        sessions: session_count(conn, from_ms, to_ms)?,
        tokens: usage::tokens(conn, from_ms, to_ms)?,
    })
}

pub(super) fn session_count(conn: &Connection, from: i64, to: i64) -> Result<i64, ApiError> {
    conn.query_row(
        "SELECT COUNT(*) FROM sessions WHERE started_at>=?1 AND started_at<?2",
        rusqlite::params![from, to],
        |r| r.get(0),
    )
    .map_err(|e| ApiError::Internal(format!("query session count: {e}")))
}

/// Read an existing store without creating files, changing pragmas, or migrating schema.
pub fn read_summary(path: &std::path::Path, from_ms: i64, to_ms: i64) -> Result<TimelineSummary, ApiError> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| ApiError::Io(format!("open timeline: {e}")))?;
    conn.busy_timeout(std::time::Duration::from_millis(250))
        .map_err(|e| ApiError::Internal(format!("set read timeout: {e}")))?;
    summary(&conn, from_ms, to_ms)
}

pub fn heatmap(conn: &Connection, q: HeatmapQuery) -> Result<Vec<HeatmapPoint>, ApiError> {
    if matches!(q.metric, Metric::EventSessions) {
        return usage::event_sessions(conn, &q);
    }
    if matches!(q.metric, Metric::Tokens) {
        return usage::heatmap(conn, &q);
    }
    let dates = generate_date_range(&q.from, &q.to)?;
    if dates.is_empty() {
        return Ok(Vec::new());
    }

    let start_ms = date_to_utc_ms(parse_ymd(&q.from)?);
    let end_ms = date_to_utc_ms(parse_ymd(&q.to)?) + MS_PER_DAY - 1;

    let select_metric = match q.metric {
        Metric::Sessions => "COUNT(*)".to_string(),
        Metric::Turns => "SUM(turns)".to_string(),
        Metric::Tokens | Metric::EventSessions => unreachable!("event metrics are queried from the usage ledger"),
    };

    let mut sql = format!(
        "SELECT date(started_at / 1000, 'unixepoch') AS day, {select_metric} AS value \
         FROM sessions WHERE started_at >= ? AND started_at <= ?"
    );
    let mut args: Vec<rusqlite::types::Value> = vec![start_ms.into(), end_ms.into()];
    if let Some(p) = q.project.as_ref() {
        sql.push_str(" AND project = ?");
        args.push(p.clone().into());
    }
    sql.push_str(" GROUP BY day");

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| ApiError::Internal(format!("prepare heatmap sql: {e}")))?;
    let rows: Vec<(String, i64)> = stmt
        .query_map(params_from_iter(args), |row| {
            let day: String = row.get(0)?;
            let value: Option<i64> = row.get(1)?;
            Ok((day, value.unwrap_or(0)))
        })
        .map_err(|e| ApiError::Internal(format!("query heatmap: {e}")))?
        .collect::<Result<_, _>>()
        .map_err(|e| ApiError::Internal(format!("collect heatmap: {e}")))?;

    let value_map: std::collections::HashMap<String, i64> = rows.into_iter().collect();
    Ok(dates
        .into_iter()
        .map(|date| HeatmapPoint {
            value: value_map.get(&date).copied().unwrap_or(0),
            date,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::test_db::{date_ms, empty_db, insert_session};

    #[test]
    fn legacy_summary_preserves_half_open_session_counts_and_token_totals() {
        let conn = empty_db();
        insert_session(&conn, "before", "a", 999, 1, 900, 0, 0);
        insert_session(&conn, "start", "a", 1000, 1, 100, 20, 5);
        insert_session(&conn, "inside", "b", 1999, 1, 200, 40, 10);
        insert_session(&conn, "end", "b", 2000, 1, 900, 0, 0);
        assert_eq!(
            summary(&conn, 1000, 2000).unwrap(),
            TimelineSummary {
                sessions: 2,
                tokens: 375
            }
        );
        assert_eq!(summary(&conn, 3000, 4000).unwrap(), TimelineSummary::default());
        assert!(summary(&conn, 2000, 1000).is_err());
    }

    #[test]
    fn read_summary_does_not_create_a_missing_store_and_recovers_when_created() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("timeline.db");
        assert!(read_summary(&path, 0, 2000).is_err());
        assert!(!path.exists());
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE sessions(started_at INTEGER, tokens_input INTEGER, tokens_output INTEGER, tokens_cached INTEGER, agent_name TEXT);
        INSERT INTO sessions VALUES(1000, 10, 20, 30, NULL);").unwrap();
        assert_eq!(
            read_summary(&path, 0, 2000).unwrap(),
            TimelineSummary {
                sessions: 1,
                tokens: 60
            }
        );
        drop(conn);
        std::fs::write(&path, b"invalid sqlite").unwrap();
        assert!(read_summary(&path, 0, 2000).is_err());
    }

    fn seeded_three_days() -> Connection {
        let conn = empty_db();
        // 2026-01-01 — 2 sessions, 10 + 20 turns
        insert_session(&conn, "s1", "proj-a", date_ms("2026-01-01"), 10, 100, 50, 25);
        insert_session(&conn, "s2", "proj-b", date_ms("2026-01-01"), 20, 200, 100, 50);
        // 2026-01-02 — nothing
        // 2026-01-03 — 1 session, 5 turns
        insert_session(&conn, "s3", "proj-a", date_ms("2026-01-03"), 5, 30, 15, 5);
        conn
    }

    #[test]
    fn heatmap_sessions_metric_counts_sessions_per_day() {
        let conn = seeded_three_days();
        let result = heatmap(
            &conn,
            HeatmapQuery {
                from: "2026-01-01".into(),
                to: "2026-01-03".into(),
                metric: Metric::Sessions,
                project: None,
            },
        )
        .unwrap();
        assert_eq!(result.len(), 3);
        assert_eq!(
            result[0],
            HeatmapPoint {
                date: "2026-01-01".into(),
                value: 2
            }
        );
        assert_eq!(
            result[1],
            HeatmapPoint {
                date: "2026-01-02".into(),
                value: 0
            }
        );
        assert_eq!(
            result[2],
            HeatmapPoint {
                date: "2026-01-03".into(),
                value: 1
            }
        );
    }

    #[test]
    fn heatmap_turns_metric_sums_turns_per_day() {
        let conn = seeded_three_days();
        let result = heatmap(
            &conn,
            HeatmapQuery {
                from: "2026-01-01".into(),
                to: "2026-01-03".into(),
                metric: Metric::Turns,
                project: None,
            },
        )
        .unwrap();
        assert_eq!(result[0].value, 30); // 10 + 20
        assert_eq!(result[2].value, 5);
    }

    #[test]
    fn heatmap_tokens_metric_sums_input_output_cached() {
        let conn = seeded_three_days();
        conn.execute_batch("CREATE TABLE token_usage_events(source TEXT,session_id TEXT,occurred_at INTEGER,tokens_input INTEGER,tokens_output INTEGER,tokens_cached INTEGER);
    INSERT INTO token_usage_events SELECT 'unknown',session_id,started_at+43200000,tokens_input,tokens_output,tokens_cached FROM sessions;").unwrap();
        let result = heatmap(
            &conn,
            HeatmapQuery {
                from: "2026-01-01".into(),
                to: "2026-01-03".into(),
                metric: Metric::Tokens,
                project: None,
            },
        )
        .unwrap();
        // Day 1: (100+50+25) + (200+100+50) = 525
        assert_eq!(result[0].value, 525);
        // Day 3: 30+15+5 = 50
        assert_eq!(result[2].value, 50);
    }

    #[test]
    fn heatmap_project_filter_limits_to_one_project() {
        let conn = seeded_three_days();
        let result = heatmap(
            &conn,
            HeatmapQuery {
                from: "2026-01-01".into(),
                to: "2026-01-03".into(),
                metric: Metric::Sessions,
                project: Some("proj-a".into()),
            },
        )
        .unwrap();
        assert_eq!(result[0].value, 1); // only s1 on day 1
        assert_eq!(result[2].value, 1); // s3 on day 3
    }

    #[test]
    fn heatmap_returns_empty_when_from_after_to() {
        let conn = empty_db();
        let result = heatmap(
            &conn,
            HeatmapQuery {
                from: "2026-01-05".into(),
                to: "2026-01-01".into(),
                metric: Metric::Sessions,
                project: None,
            },
        )
        .unwrap();
        assert!(result.is_empty());
    }
}
