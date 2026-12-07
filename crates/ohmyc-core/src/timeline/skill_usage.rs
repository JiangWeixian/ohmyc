use rusqlite::Connection;

use super::types::{SkillUsage, SkillUsagePoint};
use crate::error::ApiError;

pub fn skill_usage(conn: &Connection) -> Result<Vec<SkillUsage>, ApiError> {
    skill_usage_for_agents(conn, None)
}

pub fn skill_usage_for_agents(conn: &Connection, agent_names: Option<&[String]>) -> Result<Vec<SkillUsage>, ApiError> {
    if agent_names.is_some_and(|names| names.is_empty()) {
        return Ok(Vec::new());
    }
    let agent_filter = agent_names
        .map(|names| {
            format!(
                "AND s.agent_name IN ({})",
                names.iter().map(|_| "?").collect::<Vec<_>>().join(",")
            )
        })
        .unwrap_or_default();
    let params: Vec<rusqlite::types::Value> = agent_names
        .unwrap_or_default()
        .iter()
        .map(|name| rusqlite::types::Value::Text(name.clone()))
        .collect();

    let mut usage = std::collections::BTreeMap::new();
    let totals_sql = format!(
        "SELECT ss.skill_name, COUNT(*), MAX(s.started_at) FROM session_skills ss \
         JOIN sessions s ON s.session_id = ss.session_id WHERE 1 = 1 {agent_filter} GROUP BY ss.skill_name"
    );
    let mut totals = conn
        .prepare(&totals_sql)
        .map_err(|e| ApiError::Internal(format!("prepare skill usage totals: {e}")))?;
    let total_rows = totals
        .query_map(rusqlite::params_from_iter(params.clone()), |row| {
            Ok(SkillUsage {
                name: row.get(0)?,
                uses: row.get(1)?,
                weekly: Vec::new(),
                last_used_at: row.get(2)?,
            })
        })
        .map_err(|e| ApiError::Internal(format!("query skill usage totals: {e}")))?;
    for row in total_rows {
        let item = row.map_err(|e| ApiError::Internal(format!("read skill usage total: {e}")))?;
        usage.insert(item.name.clone(), item);
    }

    let weekly_sql = format!(
        "SELECT ss.skill_name, strftime('%G-W%V', s.started_at / 1000, 'unixepoch', 'localtime') AS week, COUNT(*) \
         FROM session_skills ss JOIN sessions s ON s.session_id = ss.session_id \
         WHERE 1 = 1 {agent_filter} GROUP BY ss.skill_name, week ORDER BY ss.skill_name, week"
    );
    let mut weekly = conn
        .prepare(&weekly_sql)
        .map_err(|e| ApiError::Internal(format!("prepare weekly skill usage: {e}")))?;
    let weekly_rows = weekly
        .query_map(rusqlite::params_from_iter(params), |row| {
            Ok((
                row.get::<_, String>(0)?,
                SkillUsagePoint {
                    week: row.get(1)?,
                    uses: row.get(2)?,
                },
            ))
        })
        .map_err(|e| ApiError::Internal(format!("query weekly skill usage: {e}")))?;
    for row in weekly_rows {
        let (name, point) = row.map_err(|e| ApiError::Internal(format!("read weekly skill usage: {e}")))?;
        if let Some(item) = usage.get_mut(&name) {
            item.weekly.push(point);
        }
    }

    let mut usage: Vec<SkillUsage> = usage.into_values().collect();
    usage.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.name.cmp(&b.name)));
    Ok(usage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::test_db::{date_ms, empty_db, insert_session, insert_skill};

    #[test]
    fn skill_usage_aggregates_totals_and_iso_weeks() {
        let conn = empty_db();
        for (id, started) in [
            ("s1", "2026-01-05"),
            ("s2", "2026-01-06"),
            ("s3", "2025-12-31"),
            ("s4", "2026-01-12"),
        ] {
            insert_session(&conn, id, "p", date_ms(started), 1, 0, 0, 0);
        }
        insert_skill(&conn, "s1", "beta");
        insert_skill(&conn, "s2", "beta");
        insert_skill(&conn, "s3", "alpha");
        insert_skill(&conn, "s4", "beta");

        let usage = skill_usage(&conn).unwrap();
        assert_eq!(usage.len(), 2);
        assert_eq!(usage[0].name, "beta");
        assert_eq!(usage[0].uses, 3);
        assert_eq!(usage[0].weekly.len(), 2);
        assert_eq!(usage[0].weekly[0].week, "2026-W02");
        assert_eq!(usage[0].weekly[0].uses, 2);
        assert_eq!(usage[0].weekly[1].week, "2026-W03");
        assert_eq!(usage[0].weekly[1].uses, 1);
        assert_eq!(usage[1].name, "alpha");
        assert_eq!(usage[1].uses, 1);
        assert_eq!(usage[1].weekly[0].week, "2026-W01");
        assert_eq!(usage[1].weekly[0].uses, 1);
    }

    #[test]
    fn skill_usage_filters_by_agent_name() {
        let conn = empty_db();
        for (id, agent, skill) in [
            ("codex-1", "codex", "shared"),
            ("claude-1", "claude", "shared"),
            ("claude-2", "claude", "claude-only"),
        ] {
            insert_session(&conn, id, "p", date_ms("2026-01-05"), 1, 0, 0, 0);
            conn.execute(
                "UPDATE sessions SET agent_name = ?2 WHERE session_id = ?1",
                rusqlite::params![id, agent],
            )
            .unwrap();
            insert_skill(&conn, id, skill);
        }

        let usage = skill_usage_for_agents(&conn, Some(&["claude".to_string()])).unwrap();
        assert_eq!(usage.len(), 2);
        let shared = usage.iter().find(|item| item.name == "shared").unwrap();
        assert_eq!(shared.uses, 1);
        let claude_only = usage.iter().find(|item| item.name == "claude-only").unwrap();
        assert_eq!(claude_only.uses, 1);
        assert!(usage.iter().all(|item| item.weekly.iter().all(|point| point.uses == 1)));
    }

    #[test]
    fn skill_usage_reports_the_most_recent_use() {
        let conn = empty_db();
        for (id, started) in [("s1", "2026-01-05"), ("s2", "2026-01-12"), ("s3", "2025-12-31")] {
            insert_session(&conn, id, "p", date_ms(started), 1, 0, 0, 0);
            insert_skill(&conn, id, "review");
        }

        let usage = skill_usage(&conn).unwrap();
        assert_eq!(usage[0].last_used_at, date_ms("2026-01-12"));
    }

    #[test]
    fn skill_usage_returns_empty_when_no_rows_exist() {
        let conn = empty_db();
        assert!(skill_usage(&conn).unwrap().is_empty());
    }
}
