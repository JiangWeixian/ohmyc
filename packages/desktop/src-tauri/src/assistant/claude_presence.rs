use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ohmyc_core::assistant::{AssistantAgentId, AssistantStore, HostEvent, SessionKey, SessionLocator};
use serde::Deserialize;
use tokio::process::Command;

use super::ingest::next_client_id;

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
}

pub(super) struct OpenSession {
    key: SessionKey,
    title: Option<String>,
    cwd: Option<String>,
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
                    locator: SessionLocator::Attached,
                    title: session.title,
                    cwd: session.cwd,
                    occurred_at_ms: now,
                },
            );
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
    parse_open_sessions(&output.stdout)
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
}
