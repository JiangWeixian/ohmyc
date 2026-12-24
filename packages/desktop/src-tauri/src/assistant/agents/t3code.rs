//! Read the local T3 Code v2 projection. Never open a writable connection or
//! infer a thread from its provider's session ID.
use std::path::PathBuf;

use ohmyc_core::assistant::types::{is_uuid, TurnOutcome};
use ohmyc_core::assistant::{AssistantAgentId, HostEvent, JumpOutcome, SessionKey, TurnOrder};
use rusqlite::{Connection, OpenFlags};

use crate::assistant::jump::Runner;

fn userdata() -> Option<PathBuf> {
    let base = std::env::var_os("T3CODE_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| ohmyc_core::providers::paths::home_dir().ok().map(|p| p.join(".t3")))?;
    Some(base.join("userdata"))
}

fn database() -> Option<Connection> {
    let db = Connection::open_with_flags(userdata()?.join("statev2.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    db.busy_timeout(std::time::Duration::from_millis(200)).ok()?;
    Some(db)
}

// A successful empty query means T3 is available but idle. The watcher
// supplies Default after the database has been unavailable beyond its grace period.
#[derive(Default, PartialEq)]
pub(in crate::assistant) enum Threads {
    #[default]
    Unavailable,
    Connected(Vec<HostEvent>),
}

pub(in crate::assistant) async fn read() -> Option<Threads> {
    tokio::task::spawn_blocking(|| snapshot(&database()?).ok().map(Threads::Connected))
        .await
        .ok()
        .flatten()
}

// Select the latest run first, then filter. An earlier unread run must not
// reappear after the latest run is visited, settled or cancelled.
const QUERY: &str = "
SELECT t.thread_id, t.title, p.title, r.run_id, r.status,
       CAST(round(unixepoch(r.requested_at,'subsec') * 1000) AS INTEGER),
       CAST(round(unixepoch(r.completed_at,'subsec') * 1000) AS INTEGER),
       CASE WHEN r.status='completed' THEN
         (SELECT substr(json_extract(m.payload_json,'$.text'),1,512)
          FROM orchestration_v2_projection_messages m
          WHERE m.thread_id=t.thread_id AND m.run_id=r.run_id AND m.role='assistant' AND m.streaming=0
          ORDER BY m.created_at DESC LIMIT 1) END,
       EXISTS(SELECT 1 FROM orchestration_v2_projection_runtime_requests q
              WHERE q.thread_id=t.thread_id AND q.status='pending' AND q.kind NOT IN ('user_input','auth_refresh'))
FROM orchestration_v2_projection_threads t
JOIN projection_projects p ON p.project_id=t.project_id
JOIN orchestration_v2_projection_runs r ON r.thread_id=t.thread_id AND r.ordinal=(
  SELECT max(ordinal) FROM orchestration_v2_projection_runs WHERE thread_id=t.thread_id)
WHERE t.deleted_at IS NULL AND t.archived_at IS NULL AND p.deleted_at IS NULL AND p.archived_at IS NULL
  AND (r.status IN ('preparing','queued','starting','running','waiting') OR
       (r.status IN ('completed','failed','interrupted','cancelled')
        AND r.completed_at > coalesce(json_extract(t.payload_json,'$.lastVisitedAt'),'')
        AND r.completed_at > coalesce(json_extract(t.payload_json,'$.settledAt'),'')))
ORDER BY t.thread_id";

fn snapshot(db: &Connection) -> rusqlite::Result<Vec<HostEvent>> {
    let mut stmt = db.prepare(QUERY)?;
    let mut rows = stmt.query([])?;
    let mut events = Vec::new();
    while let Some(row) = rows.next()? {
        let session_id: String = row.get(0)?;
        if !is_uuid(&session_id) {
            continue;
        }
        let key = SessionKey {
            agent: AssistantAgentId::T3Code,
            session_id,
        };
        let title = row.get(1)?;
        let project = row.get(2)?;
        let turn_order = TurnOrder {
            turn_id: row.get(3)?,
            host_started_at_ms: row.get(5)?,
        };
        let event_id = turn_order.turn_id.clone();
        let status: String = row.get(4)?;
        let outcome = match status.as_str() {
            "completed" => TurnOutcome::Replied,
            "failed" => TurnOutcome::Failed,
            "interrupted" | "cancelled" => TurnOutcome::Interrupted,
            _ => {
                let occurred_at_ms = turn_order.host_started_at_ms;
                if row.get::<_, bool>(8)? {
                    events.push(HostEvent::ApprovalRequested {
                        event_id: format!("approval:{event_id}"),
                        key: key.clone(),
                        source_id: "t3code".into(),
                        request_id: event_id.clone(),
                        summary: String::new(),
                        subagent_session_id: None,
                        occurred_at_ms,
                    });
                }
                events.push(HostEvent::TurnStarted {
                    event_id,
                    key,
                    turn_order,
                    title,
                    project,
                    cwd: None,
                    occurred_at_ms,
                });
                continue;
            }
        };
        events.push(HostEvent::TurnFinished {
            event_id,
            key,
            turn_order,
            title,
            project,
            cwd: None,
            outcome,
            reply_preview: row.get(7)?,
            occurred_at_ms: row.get(6)?,
        });
    }
    Ok(events)
}

fn thread_url(environment: &str, thread: &str) -> Option<String> {
    (is_uuid(environment) && is_uuid(thread)).then(|| format!("t3code://threads/{environment}/{thread}"))
}

// No row means the thread was removed or archived between polling and clicking.
fn visit(db: &Connection, thread: &str) -> Option<String> {
    db.query_row(
        "SELECT coalesce(json_extract(payload_json,'$.lastVisitedAt'),'')
         FROM orchestration_v2_projection_threads
         WHERE thread_id=? AND deleted_at IS NULL AND archived_at IS NULL",
        [thread],
        |row| row.get(0),
    )
    .ok()
}

fn landed(db: &Connection, thread: &str, before: &str, foreground: Option<&str>) -> bool {
    foreground == Some("com.t3tools.t3code") && visit(db, thread).is_some_and(|after| after.as_str() > before)
}

pub(in crate::assistant) fn jump(thread: &str, runner: &impl Runner) -> JumpOutcome {
    let url = userdata()
        .and_then(|dir| std::fs::read_to_string(dir.join("environment-id")).ok())
        .and_then(|env| thread_url(env.trim(), thread));
    let Some((url, db, before)) = url.and_then(|url| {
        let db = database()?;
        let before = visit(&db, thread)?;
        Some((url, db, before))
    }) else {
        return JumpOutcome::Unavailable {
            reason: "T3 Code thread link unavailable".into(),
        };
    };
    if runner.run("/usr/bin/open", &[&url]).is_none() {
        return JumpOutcome::Failed {
            reason: "Could not open T3 Code".into(),
        };
    }
    // Launch Services only confirms dispatch. Require a new visit to this exact thread.
    for _ in 0..15 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if landed(
            &db,
            thread,
            &before,
            crate::assistant::jump::frontmost_bundle_id().as_deref(),
        ) {
            return JumpOutcome::Confirmed;
        }
    }
    JumpOutcome::Unconfirmed {
        reason: "T3 Code did not confirm the thread switch".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohmyc_core::assistant::{AssistantStatus, AssistantStore};

    const ID: &str = "003a4d31-465d-40dc-bdb8-014172ccccca";

    #[test]
    #[ignore = "requires an active local T3 Code database"]
    fn live_snapshot_read_only() {
        let db = database().expect("local T3 Code database");
        let mut store = AssistantStore::new();
        store.replace_t3_threads(Some(&snapshot(&db).unwrap()));
        let panel = store.snapshot();
        let t3 = panel
            .agents
            .iter()
            .find(|a| a.agent == AssistantAgentId::T3Code)
            .unwrap();
        assert!(t3.live);
        assert!(t3
            .sessions
            .iter()
            .any(|s| s.status == AssistantStatus::Working && s.can_jump));
    }

    #[test]
    #[ignore = "opens the active T3CODE_THREAD_ID in the local T3 Code desktop app"]
    fn live_thread_jump() {
        let key = SessionKey {
            agent: AssistantAgentId::T3Code,
            session_id: std::env::var("T3CODE_THREAD_ID").expect("run from an active T3 thread"),
        };
        let db = database().expect("local T3 Code database");
        let mut store = AssistantStore::new();
        for event in snapshot(&db).unwrap() {
            store.apply(event);
        }
        let panel = store.snapshot();
        let row = panel
            .agents
            .iter()
            .find(|a| a.agent == key.agent)
            .and_then(|a| a.sessions.iter().find(|s| s.session_id == key.session_id))
            .expect("current thread in the panel");
        assert_eq!(row.status, AssistantStatus::Working);
        assert!(row.can_jump);
        let before = visit(&db, &key.session_id).unwrap();
        let result = crate::assistant::jump::open(&key, || store.locator(&key), || {});
        let after = visit(&db, &key.session_id).unwrap();
        eprintln!(
            "T3 Code foreground: {}, visit advanced: {}",
            crate::assistant::jump::frontmost_bundle_id().as_deref() == Some("com.t3tools.t3code"),
            after > before
        );
        assert_eq!(result, JumpOutcome::Confirmed);
        assert!(after > before);
    }

    #[test]
    fn only_local_uuid_pairs_form_thread_links() {
        assert_eq!(thread_url(ID, ID).unwrap(), format!("t3code://threads/{ID}/{ID}"));
        assert!(thread_url("../", ID).is_none());
        assert!(thread_url(ID, "other?thread").is_none());
    }

    #[test]
    fn landing_requires_foreground_and_a_fresh_visit_to_the_exact_thread() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE orchestration_v2_projection_threads(thread_id,payload_json,deleted_at,archived_at);
             INSERT INTO orchestration_v2_projection_threads VALUES
             ('target',json_object('lastVisitedAt','2026-12-21T01:00:00.000Z'),NULL,NULL),
             ('other',json_object('lastVisitedAt','2026-12-21T01:05:00.000Z'),NULL,NULL);",
        )
        .unwrap();
        let before = visit(&db, "target").unwrap();
        let t3 = Some("com.t3tools.t3code");
        assert!(!landed(&db, "target", &before, t3));
        db.execute_batch("UPDATE orchestration_v2_projection_threads SET payload_json=json_object('lastVisitedAt','2026-12-21T01:06:00.000Z') WHERE thread_id='target'").unwrap();
        assert!(!landed(&db, "target", &before, None));
        assert!(!landed(&db, "target", &before, Some("other.app")));
        assert!(landed(&db, "target", &before, t3));
        db.execute_batch("UPDATE orchestration_v2_projection_threads SET archived_at=1")
            .unwrap();
        assert!(!landed(&db, "target", &before, t3));
    }

    #[test]
    fn tracks_runs_and_drops_visited_or_archived_threads() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(&format!(r#"
          CREATE TABLE projection_projects(project_id,title,deleted_at,archived_at);
          CREATE TABLE orchestration_v2_projection_threads(thread_id,project_id,title,payload_json,deleted_at,archived_at);
          CREATE TABLE orchestration_v2_projection_runs(thread_id,run_id,ordinal,status,requested_at,completed_at);
          CREATE TABLE orchestration_v2_projection_messages(thread_id,run_id,role,streaming,created_at,payload_json);
          CREATE TABLE orchestration_v2_projection_runtime_requests(thread_id,status,kind);
          INSERT INTO projection_projects VALUES(1,'project',NULL,NULL);
          INSERT INTO orchestration_v2_projection_threads VALUES('{ID}',1,'task','{{}}',NULL,NULL);
          INSERT INTO orchestration_v2_projection_runs VALUES('{ID}','run',1,'running','2026-12-21T01:00:00.000Z',NULL);
          INSERT INTO orchestration_v2_projection_messages VALUES('{ID}','run','assistant',0,1,'{{"text":"done"}}');
        "#)).unwrap();
        assert_eq!(visit(&db, ID).as_deref(), Some(""));
        let mut store = AssistantStore::new();
        let rows = |store: &mut AssistantStore| {
            store.replace_t3_threads(Some(&snapshot(&db).unwrap()));
            store
                .snapshot()
                .agents
                .into_iter()
                .find(|a| a.agent == AssistantAgentId::T3Code)
                .unwrap()
                .sessions
        };
        assert_eq!(rows(&mut store)[0].status, AssistantStatus::Working);
        db.execute(
            "INSERT INTO orchestration_v2_projection_runtime_requests VALUES(?,'pending','command')",
            [ID],
        )
        .unwrap();
        assert_eq!(rows(&mut store)[0].status, AssistantStatus::NeedsApproval);
        db.execute_batch(
            "UPDATE orchestration_v2_projection_runtime_requests SET status='resolved';
            UPDATE orchestration_v2_projection_runs SET status='completed',completed_at='2026-12-21T01:01:00.000Z';",
        )
        .unwrap();
        let reply = rows(&mut store).remove(0);
        assert_eq!(reply.reply_preview.as_deref(), Some("done"));
        assert!(reply.can_jump);
        let key = SessionKey {
            agent: AssistantAgentId::T3Code,
            session_id: ID.into(),
        };
        assert!(store.mark_viewed(&key, "run", reply.last_activity_at_ms));
        assert!(rows(&mut store).is_empty());
        db.execute("INSERT INTO orchestration_v2_projection_runs VALUES(?,'next',2,'failed','2026-12-21T01:02:00.000Z','2026-12-21T01:03:00.000Z')",[ID]).unwrap();
        assert_eq!(rows(&mut store)[0].status, AssistantStatus::Failed);
        db.execute_batch("UPDATE orchestration_v2_projection_threads SET payload_json=json_object('lastVisitedAt','2026-12-21T01:04:00.000Z');").unwrap();
        assert!(snapshot(&db).unwrap().is_empty());
        db.execute_batch("UPDATE orchestration_v2_projection_threads SET payload_json='{}',archived_at=1;")
            .unwrap();
        assert!(snapshot(&db).unwrap().is_empty());
        assert!(rows(&mut store).is_empty());
        assert!(store.locator(&key).is_none());
        let connected = |store: &AssistantStore| {
            store
                .snapshot()
                .agents
                .iter()
                .any(|a| a.agent == AssistantAgentId::T3Code && a.live)
        };
        assert!(connected(&store));
        store.replace_t3_threads(None);
        assert!(!connected(&store));
        assert!(visit(&db, ID).is_none());
    }
}
