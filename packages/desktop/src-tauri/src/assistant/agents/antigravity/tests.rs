use super::*;
use crate::assistant::ingest;
use ohmyc_core::assistant::{AssistantSession, AssistantStatus, TurnOrder};
use std::sync::{Arc, Mutex};

const A: &str = "52e87c55-a3d1-4d18-85f5-01b101021042";
const B: &str = "669a43b6-4645-4875-8f99-7e0b94043bee";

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

#[test]
fn side_questions_resolve_to_one_root_and_history_is_not_loaded() {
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
    for ids in [vec![B], vec![A, B]] {
        let found = sessions(&db, ids.into_iter().map(str::to_owned).collect()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[A].title, "Main");
        assert_eq!(found[A].cwd.as_deref(), Some("/tmp/my project"));
        assert!(found[A].busy);
    }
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
            "rootConversationId":id,"transcriptPath":transcript,"lastUserInput":"Hello"});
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
    report(B, true);
    assert_eq!(row(A).status, AssistantStatus::Working);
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
