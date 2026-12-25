use super::*;
use crate::assistant::ingest;
use ohmyc_core::assistant::{AssistantSession, AssistantStatus, TurnOrder};
use std::sync::{Arc, Mutex};

const A: &str = "52e87c55-a3d1-4d18-85f5-01b101021042";
const B: &str = "669a43b6-4645-4875-8f99-7e0b94043bee";
const C: &str = "e30d67f4-58b1-4ccf-a2f1-c8013c67df92";

fn rows(store: &AssistantStore) -> Vec<AssistantSession> {
    store
        .snapshot()
        .agents
        .into_iter()
        .find(|a| a.agent == AssistantAgentId::Antigravity)
        .unwrap()
        .sessions
}

fn open(busy: bool) -> Snapshot {
    let sessions = [A, B]
        .into_iter()
        .map(|id| {
            (
                id.to_string(),
                Session {
                    title: "Same title".into(),
                    cwd: Some("/my/project".into()),
                    project: "project".into(),
                    busy: busy && id == B,
                },
            )
        })
        .collect();
    Snapshot {
        running: true,
        sessions,
    }
}

#[test]
fn only_desktop_owned_locks_can_bind() {
    let exe = Path::new("/path with space/bin/language_server");
    let ps = "   1  22 /path with space/bin/language_server\n  10  33 /other/bin/language_server\n 10 44 /path with space/bin/language_server";
    assert_eq!(servers(ps, 10, exe), ["44"]);
    let files = format!(
        "p44\nn/base/{A}.lock\nn/base/{B}.lock.deleted\nn/other/{B}.lock\nn/base/stale.lock\nn/base/nested/{B}.lock"
    );
    assert_eq!(held_ids(&files, Path::new("/base")), HashSet::from([A.to_owned()]));
}

fn side_question_db() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(&format!(r#"
        CREATE TABLE conversation_summaries(conversation_id, title, workspace_uris, project_id, status, parent_conversation_id);
        CREATE TABLE conversation_parents(conversation_id, parent_id);
        INSERT INTO conversation_summaries VALUES
          ('{A}','Main','["file:///tmp/my%20project"]','p','CASCADE_RUN_STATUS_RUNNING',''),
          ('{B}','Side','[]','p','', '{A}'),
          ('12345678-1111-2222-3333-444455556666','Old','[]','p','','');
        INSERT INTO conversation_parents VALUES ('{B}','{A}');
    "#)).unwrap();
    db
}

#[test]
fn side_questions_resolve_to_one_root_and_history_is_not_loaded() {
    let db = side_question_db();
    for ids in [vec![B], vec![A, B]] {
        let found = sessions(Path::new("/unused"), &db, ids.into_iter().map(str::to_owned).collect()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[A].title, "Main");
        assert_eq!(found[A].cwd.as_deref(), Some("/tmp/my project"));
        assert!(found[A].busy);
    }
}

#[test]
fn running_side_questions_keep_one_working_parent_until_the_last_one_stops() {
    let db = side_question_db();
    db.execute_batch(&format!(
        r#"
        UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_IDLE' WHERE conversation_id='{A}';
        UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_RUNNING' WHERE conversation_id='{B}';
        INSERT INTO conversation_summaries VALUES ('{C}','Second','[]','p','CASCADE_RUN_STATUS_RUNNING','{A}');
        INSERT INTO conversation_parents VALUES ('{C}','{A}');
    "#
    ))
    .unwrap();

    let mut store = AssistantStore::new();
    let mut presence = Presence::default();
    let mut poll = |ids: &[&str], now, expected| {
        let sessions = sessions(Path::new("/unused"), &db, ids.iter().map(|s| s.to_string()).collect()).unwrap();
        presence.update(
            &mut store,
            Snapshot {
                running: true,
                sessions,
            },
            now,
        );
        let list = rows(&store);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].session_id, A);
        assert_eq!(list[0].title, "Main");
        assert!(list[0].can_jump);
        assert_eq!(list[0].status, expected);
        assert!(list[0].unread_turn_id.is_none());
    };

    poll(&[B], 1, AssistantStatus::Working);
    poll(&[A, B, C], 2, AssistantStatus::Working);
    db.execute(
        "UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_IDLE' WHERE conversation_id=?1",
        [B],
    )
    .unwrap();
    poll(&[A, B, C], 3, AssistantStatus::Working);
    poll(&[A, B], 4, AssistantStatus::Recent);
    poll(&[A, C], 5, AssistantStatus::Working);
    db.execute(
        "UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_IDLE' WHERE conversation_id=?1",
        [C],
    )
    .unwrap();
    poll(&[A, C], 6, AssistantStatus::Recent);
}

#[test]
fn side_question_without_a_summary_uses_only_recent_live_steps() {
    let db = side_question_db();
    db.execute("DELETE FROM conversation_summaries WHERE conversation_id=?1", [B])
        .unwrap();
    db.execute("UPDATE conversation_summaries SET status='CASCADE_RUN_STATUS_IDLE'", [])
        .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let logs = temp.path().join("brain").join(B).join(".system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    let file = logs.join("transcript.jsonl");
    let busy = || sessions(temp.path(), &db, HashSet::from([B.to_owned()])).unwrap()[A].busy;

    assert!(!busy());
    std::fs::write(
        &file,
        r#"{"type":"USER_INPUT","source":"USER_EXPLICIT","status":"DONE"}"#,
    )
    .unwrap();
    assert!(busy());
    std::fs::write(
        &file,
        r#"{"type":"PLANNER_RESPONSE","source":"MODEL","status":"DONE","tool_calls":[{}]}"#,
    )
    .unwrap();
    assert!(busy());
    std::fs::write(&file, r#"{"type":"GENERIC","source":"MODEL","status":"DONE"}"#).unwrap();
    assert!(busy());
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    assert!(!busy());

    std::fs::write(
        &file,
        r#"{"type":"GENERIC","source":"MODEL","status":"RUNNING"}
{"type":"PLANNER_RESPONSE","source":"MODEL","status":"DONE"}
"#,
    )
    .unwrap();
    assert!(!busy());
    std::fs::write(&file, r#"{"type":"GENERIC","source":"MODEL","status":"ERROR"}"#).unwrap();
    assert!(!busy());
    std::fs::write(&file, "{partial").unwrap();
    assert!(!busy());
}

#[test]
fn presence_tracks_same_title_sessions_independently_until_closed() {
    let mut store = AssistantStore::new();
    let mut presence = Presence::default();
    assert!(presence.update(&mut store, open(true), 1));
    assert!(!presence.update(&mut store, open(true), 2));
    let list = rows(&store);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].session_id, B);
    assert_eq!(list[0].status, AssistantStatus::Working);
    assert_eq!(list[1].status, AssistantStatus::Recent);
    assert!(list.iter().all(|row| row.can_jump && row.project == "project"));
    let mut only_a = open(false);
    only_a.sessions.remove(B);
    assert!(presence.update(&mut store, only_a, 3));
    assert_eq!(rows(&store)[0].session_id, A);
    assert!(store
        .locator(&SessionKey {
            agent: AssistantAgentId::Antigravity,
            session_id: B.into()
        })
        .is_none());
    assert!(presence.update(&mut store, Snapshot::default(), 4));
    assert!(rows(&store).is_empty());
}

fn start_turn(store: &mut AssistantStore) -> (SessionKey, TurnOrder) {
    let key = SessionKey {
        agent: AssistantAgentId::Antigravity,
        session_id: B.into(),
    };
    let order = TurnOrder {
        host_started_at_ms: 10,
        turn_id: "t".into(),
    };
    store.apply(HostEvent::TurnStarted {
        key: key.clone(),
        event_id: "start".into(),
        turn_order: order.clone(),
        title: None,
        cwd: None,
        project: None,
        occurred_at_ms: 10,
    });
    (key, order)
}

#[test]
fn side_replies_are_viewed_independently_in_completion_order() {
    let mut store = AssistantStore::new();
    Presence::default().update(&mut store, open(false), 1);
    let (key, main) = start_turn(&mut store);
    let finish = |order: TurnOrder, at| HostEvent::TurnFinished {
        event_id: format!("stop-{at}"),
        key: key.clone(),
        turn_order: order,
        title: None,
        cwd: None,
        project: None,
        occurred_at_ms: at,
        outcome: ohmyc_core::assistant::types::TurnOutcome::Replied,
        reply_preview: None,
    };
    let side = |id| TurnOrder {
        host_started_at_ms: 12,
        turn_id: format!("btw:{id}:step:0000000000000001"),
    };
    let first = side(C);
    let second = side("12ea9e04-41af-4c5f-b21e-78f75e50cbe8");
    assert!(store.apply(finish(second.clone(), 30)));
    assert!(store.apply(finish(first.clone(), 20)));
    let newest = rows(&store).remove(0);
    assert_eq!(newest.session_id, B);
    assert_eq!(newest.unread_turn_id.as_ref(), Some(&second.turn_id));
    assert_eq!(newest.concurrent_work, Some(true));
    assert!(store.mark_viewed(&key, &second.turn_id, 31));
    assert_eq!(rows(&store)[0].unread_turn_id.as_ref(), Some(&first.turn_id));
    assert!(store.apply(finish(main.clone(), 40)));
    assert!(store.mark_viewed(&key, &first.turn_id, 41));
    let last = rows(&store).remove(0);
    assert_eq!(last.unread_turn_id.as_ref(), Some(&main.turn_id));
    assert_eq!(last.concurrent_work, None);
    assert!(store.mark_viewed(&key, &main.turn_id, 42));
    assert!(rows(&store).iter().all(|s| s.unread_turn_id.is_none()));
}

#[test]
fn losing_a_lock_mid_turn_keeps_the_row_until_grace_ends_or_the_host_exits() {
    let mut store = AssistantStore::new();
    let mut presence = Presence::default();
    presence.update(&mut store, open(false), 1);
    let (key, _) = start_turn(&mut store);
    presence.update(&mut store, open(true), 60_000);

    let only_a = || {
        let mut snapshot = open(false);
        snapshot.sessions.remove(B);
        snapshot
    };
    presence.update(&mut store, only_a(), 60_001);
    let list = rows(&store);
    assert_eq!(list[0].session_id, B);
    assert_eq!(list[0].status, AssistantStatus::Working);
    assert_eq!(store.locator(&key), Some(SessionLocator::Attached));

    // Seeing B busy again cancels the first countdown.
    presence.update(&mut store, open(true), 75_000);
    presence.update(&mut store, only_a(), 80_000);
    presence.update(&mut store, only_a(), 105_000);
    assert_eq!(rows(&store)[0].session_id, B);
    presence.update(&mut store, Snapshot::default(), 106_000);
    assert!(rows(&store).is_empty());
    assert!(store.locator(&key).is_none());
    presence.update(&mut store, only_a(), 107_000);
    assert_eq!(rows(&store)[0].session_id, A);
}

#[test]
fn missing_stop_cannot_leave_a_permanent_working_row_or_invent_a_reply() {
    let mut store = AssistantStore::new();
    let mut presence = Presence::default();
    presence.update(&mut store, open(false), 1);
    let (key, order) = start_turn(&mut store);
    presence.update(&mut store, open(false), 5000);
    assert_eq!(rows(&store)[0].status, AssistantStatus::Working);
    presence.update(&mut store, open(true), 60_000);
    assert_eq!(rows(&store)[0].status, AssistantStatus::Working);
    presence.update(&mut store, open(false), 65_000);
    presence.update(&mut store, open(false), 94_999);
    assert_eq!(rows(&store)[0].status, AssistantStatus::Working);
    presence.update(&mut store, open(false), 95_000);
    assert!(rows(&store)
        .iter()
        .all(|r| r.status == AssistantStatus::Recent && r.unread_turn_id.is_none()));
    // A delayed Stop is still authoritative, even if the session is no longer selected.
    let mut only_a = open(false);
    only_a.sessions.remove(B);
    presence.update(&mut store, only_a, 100_000);
    assert_eq!(rows(&store).len(), 1);
    store.apply(HostEvent::TurnFinished {
        key: key.clone(),
        event_id: "stop".into(),
        turn_order: order,
        title: None,
        cwd: None,
        project: None,
        occurred_at_ms: 101_000,
        outcome: ohmyc_core::assistant::types::TurnOutcome::Replied,
        reply_preview: None,
    });
    assert_eq!(rows(&store)[0].status, AssistantStatus::Replied);
    assert_eq!(store.locator(&key), Some(SessionLocator::Attached));
    presence.update(&mut store, Snapshot::default(), 102_000);
    assert!(store.locator(&key).is_none());
    assert_eq!(rows(&store)[0].unread_turn_id.as_deref(), Some("t"));
}

#[test]
#[ignore = "requires a running Antigravity Desktop with a loaded conversation"]
fn live_presence() {
    let found = tauri::async_runtime::block_on(read_open()).expect("Desktop metadata");
    assert!(!found.sessions.is_empty());
    let mut store = AssistantStore::new();
    Presence::default().update(&mut store, found, 1);
    for row in rows(&store) {
        assert!(row.can_jump && !row.title.is_empty() && uuid(&row.session_id));
    }
}

/// Exercise a real Timeline build in an isolated home, never the user's socket.
#[test]
#[ignore = "set OHMYC_TEST_TIMELINE to a built plugins/timeline directory"]
fn timeline_socket_roundtrip() {
    use serde_json::json;
    use std::io::Write;

    let plugin = std::env::var_os("OHMYC_TEST_TIMELINE").unwrap();
    let tmp = tempfile::Builder::new().prefix("agy").tempdir_in("/tmp").unwrap();
    let dir = tmp.path();
    let socket = dir.join(ingest::SOCKET_FILENAME);
    let store = Arc::new(Mutex::new(AssistantStore::new()));
    let _listener = ingest::spawn(
        ingest::bind(&socket).unwrap(),
        socket,
        store.clone(),
        ingest::SOURCE_GRACE,
        ingest::CLIENT_GRACE,
    );
    let mut presence = Presence::default();
    presence.update(&mut store.lock().unwrap(), open(false), 1);
    let base = dir.join(".gemini/antigravity");
    std::fs::create_dir_all(&base).unwrap();
    let host = Connection::open(base.join("conversation_summaries.db")).unwrap();
    host.execute_batch(&format!(
        "CREATE TABLE conversation_parents (conversation_id TEXT PRIMARY KEY, parent_id TEXT);
         INSERT INTO conversation_parents VALUES ('{C}', '{A}');"
    ))
    .unwrap();
    let report = |id: &str, done: bool| {
        let transcript = dir.join(format!(
            ".gemini/antigravity/brain/{id}/.system_generated/logs/transcript.jsonl"
        ));
        std::fs::create_dir_all(transcript.parent().unwrap()).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&transcript)
            .unwrap();
        let time = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let mut payload = json!({"cwd":dir,"workspacePaths":[dir],"conversationId":id.to_uppercase(),
            "rootConversationId":if id == C { A } else { id },"transcriptPath":transcript,"lastUserInput":"Hello"});
        let step = if done {
            payload["hookEventName"] = json!("Stop");
            payload["terminationReason"] = json!("NO_TOOL_CALL");
            payload["fullyIdle"] = json!(true);
            payload["executionNum"] = json!(0);
            json!({"type":"PLANNER_RESPONSE","source":"MODEL","status":"DONE","step_index":2,"created_at":time})
        } else {
            payload["hookEventName"] = json!("PreInvocation");
            payload["initialNumSteps"] = json!(1);
            payload["invocationNum"] = json!(0);
            json!({"type":"USER_INPUT","source":"USER_EXPLICIT","status":"DONE","step_index":1,"created_at":time,
                "content":"<USER_REQUEST>\nHello\n</USER_REQUEST>"})
        };
        writeln!(file, "{step}").unwrap();
        let mut child = std::process::Command::new("node")
            .args(["--no-warnings", "./dist/ingest.mjs", "--hook", "antigravity"])
            .current_dir(&plugin)
            .env("HOME", dir)
            .env("OHMYC_HOME", dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{payload}").unwrap();
        assert!(child.wait().unwrap().success());
    };
    let row = |id: &str| {
        rows(&store.lock().unwrap())
            .into_iter()
            .find(|r| r.session_id == id)
            .unwrap()
    };
    report(A, false);
    report(B, false);
    assert_eq!(row(A).status, AssistantStatus::Working);
    assert_eq!(row(B).status, AssistantStatus::Working);
    report(C, false);
    report(C, true);
    let side = row(A).unread_turn_id.expect("side reply on the parent");
    assert!(side.starts_with(&format!("btw:{C}:")));
    assert_eq!(rows(&store.lock().unwrap()).len(), 2);
    let parent = SessionKey {
        agent: AssistantAgentId::Antigravity,
        session_id: A.into(),
    };
    assert!(store.lock().unwrap().mark_viewed(&parent, &side, 2));
    assert_eq!(row(A).status, AssistantStatus::Working);
    report(A, true);
    assert_eq!(row(A).status, AssistantStatus::Replied);
    let main = row(A).unread_turn_id.unwrap();
    assert_ne!(main, side);
    assert!(store.lock().unwrap().mark_viewed(&parent, &main, 3));
    report(B, true);
    assert_eq!(row(A).status, AssistantStatus::Recent);
    assert_eq!(row(B).status, AssistantStatus::Replied);
    assert!(row(B).can_jump);
    let turn = row(B).unread_turn_id.unwrap();
    // The Hub may release B's descriptor after switching to A. B remains
    // addressable until the Hub exits or the reply is marked viewed.
    let mut only_a = open(false);
    only_a.sessions.remove(B);
    presence.update(&mut store.lock().unwrap(), only_a, 2);
    assert!(row(B).can_jump);
    presence.update(&mut store.lock().unwrap(), Snapshot::default(), 3);
    assert!(!row(B).can_jump);
    assert_eq!(row(B).unread_turn_id.as_ref(), Some(&turn));
    let key = SessionKey {
        agent: AssistantAgentId::Antigravity,
        session_id: B.into(),
    };
    assert!(store
        .lock()
        .unwrap()
        .mark_viewed(&key, &turn, chrono::Utc::now().timestamp_millis()));
    assert!(rows(&store.lock().unwrap()).is_empty());
}
