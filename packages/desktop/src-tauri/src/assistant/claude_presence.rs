use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ohmyc_core::assistant::{AssistantAgentId, AssistantStore, HostEvent, SessionKey, SessionLocator};
use serde::Deserialize;
use tokio::process::Command;

use super::jump::Runner;
use super::{ghostty, ingest::next_client_id};

pub(super) const POLL_INTERVAL: Duration = Duration::from_secs(5);
const QUERY_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentViewRow {
    kind: Option<String>,
    pid: Option<u32>,
    session_id: Option<String>,
    name: Option<String>,
    cwd: Option<String>,
    status: Option<String>,
    tmux: Option<String>,
}

pub(super) struct OpenSession {
    key: SessionKey,
    title: Option<String>,
    cwd: Option<String>,
    busy: bool,
    locator: SessionLocator,
}

#[derive(Default)]
pub(super) struct ClaudePresence {
    clients: HashMap<u32, u64>,
}

impl ClaudePresence {
    pub(super) fn update(&mut self, store: &mut AssistantStore, sessions: HashMap<u32, OpenSession>, now: i64) -> bool {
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
            changed |= store.set_client_busy(client_id, session.busy);
        }
        changed
    }
}

pub(super) fn binary() -> Option<PathBuf> {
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

pub(super) async fn read_open_sessions(program: &Path) -> Option<HashMap<u32, OpenSession>> {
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
    let mut sessions = parse_open_sessions(&output.stdout)?;
    let direct = tauri::async_runtime::spawn_blocking(move || {
        let mut counts = HashMap::new();
        for session in sessions.values() {
            *counts.entry(session.key.session_id.as_str()).or_insert(0usize) += 1;
        }
        let pids = sessions.iter().filter_map(|(&pid, session)| {
            let pid = i32::try_from(pid).ok()?;
            (counts.get(session.key.session_id.as_str()) == Some(&1)
                && matches_direct_session(pid, &session.key.session_id))
            .then_some(pid)
        });
        for (pid, locator) in ghostty::bindings(pids) {
            if let Some(session) = sessions.get_mut(&(pid as u32)) {
                session.locator = locator;
            }
        }
        sessions
    })
    .await
    .ok()?;
    Some(direct)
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

pub(super) fn matches_direct_session(pid: i32, session_id: &str) -> bool {
    interactive_row(pid, session_id).is_some_and(|row| row.tmux.as_deref().is_none_or(str::is_empty))
}

pub(super) fn matches_pane(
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
                        title: row.name,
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
