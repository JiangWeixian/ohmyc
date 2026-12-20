use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ohmyc_core::assistant::{AssistantAgentId, AssistantStore, HostEvent, SessionKey, SessionLocator};
use serde::Deserialize;
use tokio::process::Command;

use crate::assistant::{
    ingest::next_client_id,
    jump::{ghostty, Runner},
};

pub(in crate::assistant) const POLL_INTERVAL: Duration = Duration::from_secs(5);
const QUERY_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentViewRow {
    kind: Option<String>,
    pid: Option<u32>,
    session_id: Option<String>,
    name: Option<String>,
    name_source: Option<String>,
    cwd: Option<String>,
    status: Option<String>,
    tmux: Option<String>,
}

impl AgentViewRow {
    fn is_direct(&self) -> bool {
        self.tmux.as_deref().is_none_or(str::is_empty)
    }
}

pub(in crate::assistant) struct OpenSession {
    key: SessionKey,
    title: Option<String>,
    instance_name: Option<String>,
    cwd: Option<String>,
    busy: bool,
    locator: SessionLocator,
}

#[derive(Default)]
pub(in crate::assistant) struct ClaudePresence {
    clients: HashMap<u32, u64>,
}

impl ClaudePresence {
    pub(in crate::assistant) fn update(
        &mut self,
        store: &mut AssistantStore,
        sessions: HashMap<u32, OpenSession>,
        now: i64,
    ) -> bool {
        let mut changed = false;
        self.clients.retain(|pid, client_id| {
            let open = sessions.contains_key(pid);
            if !open {
                changed |= store.disconnect_client(*client_id);
            }
            open
        });
        for (pid, session) in sessions {
            let client_id = *self.clients.entry(pid).or_insert_with(next_client_id);
            changed |= store.apply_from_client(
                client_id,
                HostEvent::ClientBound {
                    event_id: format!("claude:{pid}:{now}"),
                    key: session.key,
                    locator: session.locator,
                    title: session.title,
                    cwd: session.cwd,
                    occurred_at_ms: now,
                },
            );
            if let Some(name) = session.instance_name {
                changed |= store.set_client_fallback_title(client_id, name);
            }
            changed |= store.set_client_busy(client_id, session.busy);
        }
        changed
    }
}

pub(in crate::assistant) fn binary() -> Option<PathBuf> {
    let mut paths = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path).map(|dir| dir.join("claude")));
    }
    if let Some(home) = std::env::var_os("HOME") {
        paths.push(PathBuf::from(home).join(".local/bin/claude"));
    }
    paths.extend(["/opt/homebrew/bin/claude", "/usr/local/bin/claude"].map(PathBuf::from));
    paths.into_iter().find(|path| path.is_file())
}

async fn query_sessions(program: &Path) -> Option<HashMap<u32, OpenSession>> {
    let mut command = Command::new(program);
    command
        .args(["agents", "--json"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if std::env::var_os("CLAUDE_CONFIG_DIR").is_none() {
        if let Some(home) = std::env::var_os("OHMYC_CLAUDE_HOME").filter(|home| !home.is_empty()) {
            command.env("CLAUDE_CONFIG_DIR", home);
        }
    }
    let output = tokio::time::timeout(QUERY_TIMEOUT, command.output()).await.ok()?.ok()?;
    if !output.status.success() {
        return None;
    }
    parse_open_sessions(&output.stdout)
}

fn unique_clients(sessions: &HashMap<u32, OpenSession>) -> impl Iterator<Item = (i32, &str)> {
    let mut counts = HashMap::new();
    for session in sessions.values() {
        *counts.entry(session.key.session_id.as_str()).or_insert(0usize) += 1;
    }
    sessions.iter().filter_map(move |(&pid, session)| {
        let id = session.key.session_id.as_str();
        (counts.get(id) == Some(&1)).then_some((i32::try_from(pid).ok()?, id))
    })
}

/// Called from the blocking jump worker, including after a permission prompt.
pub(in crate::assistant) fn direct_pid(session_id: &str) -> Option<i32> {
    let sessions = tauri::async_runtime::block_on(query_sessions(&binary()?))?;
    let (pid, _) = unique_clients(&sessions).find(|(_, id)| *id == session_id)?;
    matches_direct_session(pid, session_id).then_some(pid)
}

pub(in crate::assistant) async fn read_open_sessions(program: &Path) -> Option<HashMap<u32, OpenSession>> {
    let mut sessions = query_sessions(program).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let pids = enrich_sessions(&mut sessions, interactive_row);
        for (pid, locator) in ghostty::bindings(pids) {
            if let Some(session) = sessions.get_mut(&(pid as u32)) {
                session.locator = locator;
            }
        }
        sessions
    })
    .await
    .ok()
}

// The agents list supplies instance names. Only a matching registry row
// can identify an explicit rename. Reuse that read for direct terminal lookup.
fn enrich_sessions(
    sessions: &mut HashMap<u32, OpenSession>,
    read: impl Fn(i32, &str) -> Option<AgentViewRow>,
) -> HashSet<i32> {
    let mut direct: HashSet<_> = unique_clients(sessions).map(|(pid, _)| pid).collect();
    for (&pid, session) in sessions {
        let Ok(pid) = i32::try_from(pid) else { continue };
        let row = read(pid, &session.key.session_id);
        if !row.as_ref().is_some_and(AgentViewRow::is_direct) {
            direct.remove(&pid);
        }
        session.title = row
            .filter(|row| row.name_source.as_deref() == Some("user"))
            .and_then(|row| row.name)
            .filter(|name| !name.trim().is_empty());
    }
    direct
}

fn interactive_row(pid: i32, session_id: &str) -> Option<AgentViewRow> {
    let home = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| ohmyc_core::claude_home::resolve().ok())?;
    let bytes = std::fs::read(home.join("sessions").join(format!("{pid}.json"))).ok()?;
    let row = serde_json::from_slice::<AgentViewRow>(&bytes).ok()?;
    (row.kind.as_deref() == Some("interactive")
        && row.pid == u32::try_from(pid).ok()
        && row.session_id.as_deref() == Some(session_id))
    .then_some(row)
}

pub(in crate::assistant) fn matches_direct_session(pid: i32, session_id: &str) -> bool {
    interactive_row(pid, session_id).is_some_and(|row| row.is_direct())
}

pub(in crate::assistant) fn matches_pane(
    runner: &impl Runner,
    tmux: &str,
    socket: Option<&str>,
    pane: &str,
    pid: i32,
    session_id: &str,
) -> bool {
    let Some(socket) = socket else { return false };
    let matched = interactive_row(pid, session_id)
        .and_then(|row| row.tmux)
        .is_some_and(|target| target.rsplit_once('.').is_some_and(|(_, id)| id == pane));
    if !matched {
        return false;
    }
    let tty = runner.run("/bin/ps", &["-o", "tty=", "-p", &pid.to_string()]);
    let pane_tty = runner.run(
        tmux,
        &["-S", socket, "display-message", "-p", "-t", pane, "#{pane_tty}"],
    );
    match (tty.as_deref(), pane_tty.as_deref()) {
        (Some(tty), Some(pane_tty)) => {
            let tty = tty.trim();
            let pane_tty = pane_tty.trim();
            pane_tty.starts_with("/dev/") && pane_tty.trim_start_matches("/dev/") == tty.trim_start_matches("/dev/")
        }
        _ => false,
    }
}

fn parse_open_sessions(output: &[u8]) -> Option<HashMap<u32, OpenSession>> {
    let rows: Vec<AgentViewRow> = serde_json::from_slice(output).ok()?;
    Some(
        rows.into_iter()
            .filter(|row| row.kind.as_deref() == Some("interactive"))
            .filter_map(|row| {
                let pid = row.pid.filter(|pid| *pid > 0)?;
                let session_id = row.session_id.filter(|id| !id.trim().is_empty())?;
                Some((
                    pid,
                    OpenSession {
                        key: SessionKey {
                            agent: AssistantAgentId::Claude,
                            session_id,
                        },
                        title: None,
                        instance_name: row.name,
                        cwd: row.cwd,
                        busy: row.status.as_deref() == Some("busy"),
                        locator: SessionLocator::Attached,
                    },
                ))
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visible(store: &AssistantStore) -> Vec<String> {
        store
            .snapshot()
            .agents
            .into_iter()
            .find(|agent| agent.agent == AssistantAgentId::Claude)
            .unwrap()
            .sessions
            .into_iter()
            .map(|session| session.session_id)
            .collect()
    }

    fn discovery(pid: u32) -> HashMap<u32, OpenSession> {
        parse_open_sessions(
            format!(r#"[{{"pid":{pid},"kind":"interactive","sessionId":"one","name":"demo-1"}}]"#).as_bytes(),
        )
        .unwrap()
    }

    fn timeline_title() -> HostEvent {
        HostEvent::MetadataUpdated {
            event_id: "rename".into(),
            key: SessionKey {
                agent: AssistantAgentId::Claude,
                session_id: "one".into(),
            },
            title: Some("Manual C".into()),
            cwd: None,
            project: None,
            occurred_at_ms: 2,
        }
    }

    fn title(store: &AssistantStore) -> String {
        store
            .snapshot()
            .agents
            .into_iter()
            .flat_map(|a| a.sessions)
            .next()
            .unwrap()
            .title
    }

    #[test]
    fn discovery_keeps_a_timeline_title_across_polls_and_pid_changes() {
        let mut presence = ClaudePresence::default();
        let mut store = AssistantStore::new();
        presence.update(&mut store, discovery(11), 1);
        assert_eq!(title(&store), "demo-1");
        store.apply(timeline_title());
        assert_eq!(title(&store), "Manual C");
        presence.update(&mut store, discovery(11), 3);
        assert_eq!(title(&store), "Manual C");
        presence.update(&mut store, discovery(12), 4);
        assert_eq!(title(&store), "Manual C");
    }

    #[test]
    fn discovery_keeps_a_title_received_before_the_first_poll() {
        let mut presence = ClaudePresence::default();
        let mut store = AssistantStore::new();
        store.apply(timeline_title());
        presence.update(&mut store, discovery(11), 3);
        assert_eq!(title(&store), "Manual C");
    }

    #[test]
    fn only_a_verified_user_name_can_rename_an_existing_session() {
        let mut presence = ClaudePresence::default();
        let mut store = AssistantStore::new();
        store.apply(timeline_title());
        for (now, row, expected) in [
            (3, r#"{"name":"demo-1","nameSource":"derived"}"#, "Manual C"),
            (4, r#"{"name":"  ","nameSource":"user"}"#, "Manual C"),
            (5, r#"{"name":"Manual D","nameSource":"user"}"#, "Manual D"),
            (6, r#"{"name":"demo-1","nameSource":"derived"}"#, "Manual D"),
        ] {
            let mut sessions = discovery(11);
            enrich_sessions(&mut sessions, |_, _| Some(serde_json::from_str(row).unwrap()));
            presence.update(&mut store, sessions, now);
            assert_eq!(title(&store), expected);
        }
    }

    #[test]
    fn only_unique_session_ids_can_be_resolved_even_with_matching_titles_and_paths() {
        let sessions = parse_open_sessions(
            br#"[
            {"pid":11,"kind":"interactive","sessionId":"one","name":"Same","cwd":"/work"},
            {"pid":12,"kind":"interactive","sessionId":"two","name":"Same","cwd":"/work"},
            {"pid":13,"kind":"interactive","sessionId":"one","name":"Same","cwd":"/work"},
            {"pid":14,"kind":"background","sessionId":"two"}
        ]"#,
        )
        .unwrap();
        assert_eq!(unique_clients(&sessions).collect::<Vec<_>>(), [(12, "two")]);
    }

    #[test]
    fn only_interactive_sessions_with_a_client_are_discovered() {
        let sessions = parse_open_sessions(
            br#"[
            {"pid":11,"kind":"interactive","sessionId":"open","name":"Open session","cwd":"/work/demo","status":"idle"},
            {"pid":12,"kind":"background","sessionId":"done","state":"done"},
            {"kind":"background","sessionId":"queued","state":"blocked"},
            {"kind":"interactive","sessionId":"closed"},
            {"pid":13,"kind":"interactive"}
        ]"#,
        )
        .unwrap();

        let mut presence = ClaudePresence::default();
        let mut store = AssistantStore::new();
        assert!(presence.update(&mut store, sessions, 5));
        assert_eq!(visible(&store), ["open"]);
        assert!(parse_open_sessions(b"unknown command").is_none());
    }

    #[test]
    fn switching_and_closing_a_client_only_retires_its_own_session() {
        let mut presence = ClaudePresence::default();
        let mut store = AssistantStore::new();
        let sessions = parse_open_sessions(
            br#"[
            {"pid":11,"kind":"interactive","sessionId":"one"},
            {"pid":12,"kind":"interactive","sessionId":"one"}
        ]"#,
        )
        .unwrap();
        assert!(presence.update(&mut store, sessions, 1));
        assert_eq!(visible(&store), ["one"]);

        let sessions = parse_open_sessions(
            br#"[
            {"pid":11,"kind":"interactive","sessionId":"two"},
            {"pid":12,"kind":"interactive","sessionId":"one"}
        ]"#,
        )
        .unwrap();
        assert!(presence.update(&mut store, sessions, 2));
        assert_eq!(visible(&store), ["two", "one"]);

        let sessions = parse_open_sessions(br#"[{"pid":12,"kind":"interactive","sessionId":"one"}]"#).unwrap();
        assert!(presence.update(&mut store, sessions, 3));
        assert_eq!(visible(&store), ["one"]);
        assert!(presence.update(&mut store, HashMap::new(), 4));
        assert!(visible(&store).is_empty());
    }

    #[test]
    fn busy_discovery_drives_working_without_fabricating_an_unread_turn() {
        let mut presence = ClaudePresence::default();
        let mut store = AssistantStore::new();
        let row = |status: &str| {
            parse_open_sessions(
                format!(r#"[{{"pid":11,"kind":"interactive","sessionId":"a","status":"{status}"}}]"#).as_bytes(),
            )
            .unwrap()
        };
        let snapshot = |store: &AssistantStore| {
            store
                .snapshot()
                .agents
                .into_iter()
                .find(|agent| agent.agent == AssistantAgentId::Claude)
                .unwrap()
                .sessions
                .into_iter()
                .next()
                .unwrap()
        };
        assert!(presence.update(&mut store, row("busy"), 1));
        assert_eq!(snapshot(&store).status, ohmyc_core::assistant::AssistantStatus::Working);
        assert!(!presence.update(&mut store, row("busy"), 2));
        assert!(presence.update(&mut store, row("idle"), 3));
        let session = snapshot(&store);
        assert_eq!(session.status, ohmyc_core::assistant::AssistantStatus::Recent);
        assert!(session.unread_turn_id.is_none());
    }
}
