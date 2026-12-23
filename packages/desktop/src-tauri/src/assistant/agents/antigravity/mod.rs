//! Antigravity Desktop. The Hub owns open clients, Timeline owns turn events.
mod ax;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;
use ohmyc_core::assistant::types::is_antigravity_session_id as uuid;
use ohmyc_core::assistant::{AssistantAgentId, AssistantStore, HostEvent, JumpOutcome, SessionKey, SessionLocator};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use tauri::Url;
use tokio::process::Command;

use crate::assistant::ingest::next_client_id;

const BUNDLE: &str = "com.google.antigravity";
pub(in crate::assistant) const POLL_INTERVAL: Duration = Duration::from_secs(5);

fn desktop() -> Option<(i32, PathBuf)> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(BUNDLE)).to_vec();
    let [app] = apps.as_slice() else { return None };
    let bundle = PathBuf::from(app.bundleURL()?.path()?.to_string());
    let pid = app.processIdentifier();
    (pid > 0).then(|| (pid, bundle.join("Contents/Resources/bin/language_server")))
}

fn home() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".gemini/antigravity"))
}

async fn output(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let result = tokio::time::timeout(Duration::from_secs(2), cmd.output())
        .await
        .ok()?
        .ok()?;
    result
        .status
        .success()
        .then(|| String::from_utf8_lossy(&result.stdout).into_owned())
}

fn servers(ps: &str, owner: i32, exe: &Path) -> Vec<String> {
    ps.lines()
        .filter_map(|line| {
            let (ppid, rest) = line.trim_start().split_once(char::is_whitespace)?;
            let (pid, path) = rest.trim_start().split_once(char::is_whitespace)?;
            (ppid.parse::<i32>().ok()? == owner && pid.parse::<i32>().ok()? > 0 && Path::new(path.trim_start()) == exe)
                .then(|| pid.to_owned())
        })
        .collect()
}

// Lock files remain on disk for old conversations. Only open descriptors count.
fn held_ids(files: &str, dir: &Path) -> HashSet<String> {
    files
        .lines()
        .filter_map(|line| {
            let path = Path::new(line.strip_prefix('n')?);
            let id = path.file_name()?.to_str()?.strip_suffix(".lock")?;
            (path.parent() == Some(dir) && uuid(id)).then(|| id.to_owned())
        })
        .collect()
}

#[derive(Debug)]
struct Session {
    title: String,
    cwd: Option<String>,
    project: String,
    busy: bool,
}

fn summaries(base: &Path) -> Option<Connection> {
    let db =
        Connection::open_with_flags(base.join("conversation_summaries.db"), OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    db.busy_timeout(Duration::from_millis(150)).ok()?;
    Some(db)
}

fn metadata(db: &Connection, id: &str) -> rusqlite::Result<Option<Session>> {
    db.query_row(
        "SELECT title, workspace_uris, project_id, status FROM conversation_summaries
                  WHERE conversation_id = ?1 AND parent_conversation_id = ''",
        [id],
        |row| {
            let uris = row.get::<_, String>(1)?;
            let cwd = serde_json::from_str::<Vec<String>>(&uris)
                .ok()
                .and_then(|paths| paths.first().and_then(|s| Url::parse(s).ok()))
                .and_then(|url| url.to_file_path().ok())
                .map(|p| p.to_string_lossy().into_owned());
            Ok(Session {
                title: row.get(0)?,
                cwd,
                project: row.get(2)?,
                busy: row.get::<_, String>(3)? == "CASCADE_RUN_STATUS_RUNNING",
            })
        },
    )
    .optional()
}

fn sessions(db: &Connection, ids: HashSet<String>) -> rusqlite::Result<HashMap<String, Session>> {
    let mut query = db.prepare("SELECT parent_id FROM conversation_parents WHERE conversation_id = ?1")?;
    let mut result = HashMap::new();
    for mut id in ids {
        // A side question can hold its own descriptor. Only bind its primary conversation.
        for _ in 0..16 {
            if !uuid(&id) || result.contains_key(&id) {
                break;
            }
            if let Some(row) = metadata(db, &id)? {
                result.insert(id, row);
                break;
            }
            let Some(parent) = query.query_row([&id], |r| r.get::<_, String>(0)).optional()? else {
                break;
            };
            id = parent;
        }
    }
    Ok(result)
}

#[derive(Default)]
pub(in crate::assistant) struct Snapshot {
    running: bool,
    sessions: HashMap<String, Session>,
}

pub(in crate::assistant) async fn read_open() -> Option<Snapshot> {
    let Some((owner, exe)) = desktop() else {
        return Some(Snapshot::default());
    };
    let mut snapshot = Snapshot {
        running: true,
        ..Snapshot::default()
    };
    let ps = output("/bin/ps", &["-axo", "ppid=,pid=,comm="]).await?;
    let pids = servers(&ps, owner, &exe);
    if pids.is_empty() {
        return Some(snapshot);
    }
    let files = output("/usr/sbin/lsof", &["-nP", "-p", &pids.join(","), "-Fn"]).await?;
    let base = home()?;
    let ids = held_ids(&files, &base.join("presence"));
    if ids.is_empty() {
        return Some(snapshot);
    }
    snapshot.sessions = tauri::async_runtime::spawn_blocking(move || sessions(&summaries(&base)?, ids).ok())
        .await
        .ok()??;
    Some(snapshot)
}

#[derive(Default)]
pub(in crate::assistant) struct Presence(HashMap<String, u64>);

impl Presence {
    pub(in crate::assistant) fn update(&mut self, store: &mut AssistantStore, snapshot: Snapshot, now: i64) -> bool {
        let mut changed = false;
        let open = snapshot.sessions;
        self.0.retain(|id, client| {
            let keep = open.contains_key(id);
            if !keep {
                changed |= store.disconnect_client(*client);
            }
            keep
        });
        for (id, session) in open {
            let client = *self.0.entry(id.clone()).or_insert_with(next_client_id);
            changed |= store.apply_from_client(
                client,
                HostEvent::ClientBound {
                    event_id: format!("antigravity:{id}:{now}"),
                    key: SessionKey {
                        agent: AssistantAgentId::Antigravity,
                        session_id: id,
                    },
                    title: Some(session.title),
                    cwd: session.cwd,
                    locator: SessionLocator::Attached,
                    occurred_at_ms: now,
                },
            );
            changed |= store.set_client_busy(client, session.busy);
        }
        changed |= store.sync_antigravity(snapshot.running, now);
        changed
    }
}

fn lookup(id: &str) -> Option<Session> {
    if !uuid(id) {
        return None;
    }
    metadata(&summaries(&home()?)?, id).ok()?
}

// A short turn can finish between polls. Give its unread row the same title
// and project without marking the session open or scanning any history.
pub(in crate::assistant) fn enrich(event: &mut HostEvent) {
    let (HostEvent::TurnStarted { key, title, cwd, .. } | HostEvent::TurnFinished { key, title, cwd, .. }) = event
    else {
        return;
    };
    if key.agent != AssistantAgentId::Antigravity {
        return;
    }
    if let Some(session) = lookup(&key.session_id) {
        *title = Some(session.title);
        *cwd = session.cwd;
    }
}

pub(in crate::assistant) fn jump(id: &str) -> JumpOutcome {
    let Some((pid, _)) = desktop().filter(|_| uuid(id)) else {
        return JumpOutcome::Unavailable {
            reason: "Antigravity Desktop is not available".into(),
        };
    };
    let project = lookup(id).map(|s| s.project).filter(|p| !p.is_empty());
    ax::jump(pid, id, project.as_deref())
}
