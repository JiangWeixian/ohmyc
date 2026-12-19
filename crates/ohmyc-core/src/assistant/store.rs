//! In-memory assistant state and the reducer that applies host events to it.
//! Pure: no I/O, no clock. Status is always derived from the record, never
//! stored beside it.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::mapping::{AssistantAgentId, AGENT_SPECS};
use super::types::{
    is_codex_thread_id, AssistantAgent, AssistantSession, AssistantSnapshot, AssistantStatus, HostEvent,
    PendingApprovalSnapshot, SessionKey, SessionLocator, TurnOrder, TurnOutcome,
};

/// Event ids remembered per session for replay dedup.
const SEEN_EVENTS_PER_SESSION: usize = 128;
/// Turns remembered per session so a clicked turn id resolves to its order.
const TURNS_PER_SESSION: usize = 16;
/// Metadata held for sessions that have not started a turn yet.
const MAX_PENDING_META: usize = 256;
const MAX_TOMBSTONES: usize = 1024;
/// Rows shown per agent.
pub const MAX_SESSIONS_PER_AGENT: usize = 50;
/// How long a hook-reported session stays open after its last activity.
pub const REPORT_IDLE_TTL_MS: i64 = 2 * 60 * 60 * 1000;
/// The same limit while a turn is running: long enough for real work,
/// bounded so a finish that never arrives cannot keep the row forever.
pub const REPORT_RUNNING_TTL_MS: i64 = 4 * 60 * 60 * 1000;

fn normalize_reply_preview(raw: String) -> Option<String> {
    let text: String = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(180)
        .collect();
    (!text.is_empty()).then_some(text)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TurnPhase {
    Running(Option<String>),
    Finished(TurnOutcome, Option<String>),
    Disconnected,
}

#[derive(Debug, Clone)]
struct TurnState {
    order: TurnOrder,
    occurred_at_ms: i64,
    phase: TurnPhase,
}

#[derive(Debug, Clone)]
struct PendingApproval {
    source_id: String,
    occurred_at_ms: i64,
}

#[derive(Debug, Clone, Default)]
struct SessionRecord {
    pending_approvals: BTreeMap<String, PendingApproval>,
    turn_orders: VecDeque<TurnOrder>,
    latest_turn: Option<TurnState>,
    title: String,
    project: String,
    cwd: Option<String>,
    last_activity_at_ms: i64,
    seen_events: VecDeque<String>,
}

impl SessionRecord {
    /// Returns false when this event id was already applied.
    fn remember_event(&mut self, event_id: &str) -> bool {
        if self.seen_events.iter().any(|seen| seen == event_id) {
            return false;
        }
        if self.seen_events.len() == SEEN_EVENTS_PER_SESSION {
            self.seen_events.pop_front();
        }
        self.seen_events.push_back(event_id.to_string());
        true
    }

    fn remember_turn(&mut self, order: &TurnOrder) {
        if self.turn_orders.contains(order) {
            return;
        }
        if self.turn_orders.len() == TURNS_PER_SESSION {
            self.turn_orders.pop_front();
        }
        self.turn_orders.push_back(order.clone());
    }

    fn touch(&mut self, at_ms: i64) {
        self.last_activity_at_ms = self.last_activity_at_ms.max(at_ms);
    }

    fn set_meta(&mut self, title: Option<String>, project: Option<String>, cwd: Option<String>) {
        if let Some(title) = title.filter(|t| !t.is_empty()) {
            self.title = title;
        }
        if let Some(project) = project.filter(|p| !p.is_empty()) {
            self.project = project;
        }
        if cwd.is_some() {
            self.cwd = cwd;
        }
    }
}

#[derive(Debug, Clone, Default)]
struct PendingMeta {
    title: Option<String>,
    project: Option<String>,
    cwd: Option<String>,
}

#[derive(Debug, Clone)]
struct Tombstone {
    source_id: String,
    at_ms: i64,
}

/// Proof that the user saw a session up to one turn. Persisted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewedReceipt {
    pub key: SessionKey,
    pub order: TurnOrder,
    pub viewed_at_ms: i64,
}

/// A Timeline row offered as history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedRow {
    pub key: SessionKey,
    pub title: String,
    pub project: String,
    pub ended_at_ms: i64,
}

#[derive(Debug)]
struct ClientBinding {
    key: SessionKey,
    locator: SessionLocator,
    occurred_at_ms: i64,
    busy: bool,
}

#[derive(Debug, Default)]
pub struct AssistantStore {
    sessions: HashMap<SessionKey, SessionRecord>,
    pending_meta: HashMap<SessionKey, PendingMeta>,
    pending_meta_order: VecDeque<SessionKey>,
    connection_sources: HashMap<u64, (AssistantAgentId, String)>,
    source_last_sync_at_ms: HashMap<(AssistantAgentId, String), i64>,
    tombstones: HashMap<(AssistantAgentId, String), Tombstone>,
    viewed: HashMap<SessionKey, ViewedReceipt>,
    /// Newest binding time seen per tmux pane, kept even after the pane
    /// moves on, so a replayed older binding cannot take the pane back.
    pane_bound_at_ms: HashMap<(Option<String>, String), (i64, u64)>,
    clients: HashMap<u64, ClientBinding>,
    /// Sessions a hook-based host reported open. Unlike `clients`, nothing
    /// disconnects to end these; `expire_reports` does.
    reported: HashSet<SessionKey>,
}

impl AssistantStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add Timeline history. Never overwrites a session that is already live.
    pub fn seed(&mut self, rows: Vec<SeedRow>) {
        for row in rows {
            if self.sessions.contains_key(&row.key) {
                continue;
            }
            let record = self.create_session(&row.key);
            record.title = row.title;
            record.project = row.project;
            record.last_activity_at_ms = row.ended_at_ms;
        }
    }

    pub fn restore_viewed(&mut self, receipts: Vec<ViewedReceipt>) {
        for receipt in receipts {
            self.viewed.insert(receipt.key.clone(), receipt);
        }
    }

    pub fn viewed_receipts(&self) -> Vec<ViewedReceipt> {
        self.viewed.values().cloned().collect()
    }

    pub fn locator(&self, key: &SessionKey) -> Option<SessionLocator> {
        self.clients
            .values()
            .filter(|binding| &binding.key == key && binding.locator.is_terminal())
            .max_by_key(|binding| binding.occurred_at_ms)
            .map(|binding| binding.locator.clone())
            .or_else(|| self.codex_thread(key))
    }

    /// A closed connection can only retract its own binding.
    pub fn disconnect_client(&mut self, connection: u64) -> bool {
        self.connection_sources.remove(&connection);
        self.clients.remove(&connection).is_some()
    }

    pub fn set_client_busy(&mut self, connection: u64, busy: bool) -> bool {
        let Some(binding) = self.clients.get_mut(&connection) else {
            return false;
        };
        std::mem::replace(&mut binding.busy, busy) != busy
    }

    /// Drop hook reports with no activity inside their time limit. A turn
    /// still marked running past its limit stops counting as running.
    pub fn expire_reports(&mut self, now_ms: i64) -> bool {
        let sessions = &mut self.sessions;
        let before = self.reported.len();
        self.reported.retain(|key| {
            let Some(record) = sessions.get_mut(key) else {
                return false;
            };
            let running = record
                .latest_turn
                .as_mut()
                .filter(|turn| matches!(turn.phase, TurnPhase::Running(_)));
            let limit = if running.is_some() {
                REPORT_RUNNING_TTL_MS
            } else {
                REPORT_IDLE_TTL_MS
            };
            if now_ms - record.last_activity_at_ms <= limit {
                return true;
            }
            if let Some(turn) = running {
                turn.phase = TurnPhase::Disconnected;
            }
            false
        });
        self.reported.len() != before
    }

    /// A Codex session is its own address: the session id is the thread id
    /// `codex://threads/<id>` opens. Only sessions the host has reported
    /// live get one; history alone is not a jump target.
    fn codex_thread(&self, key: &SessionKey) -> Option<SessionLocator> {
        let live = self.reported.contains(key)
            || self
                .sessions
                .get(key)
                .is_some_and(|record| record.latest_turn.is_some());
        (key.agent == AssistantAgentId::Codex && live && is_codex_thread_id(&key.session_id)).then(|| {
            SessionLocator::CodexThread {
                thread_id: key.session_id.clone(),
            }
        })
    }

    /// Mark `turn_id` viewed. Advances the receipt only up to that turn, so
    /// a newer turn that finished meanwhile stays unread. Returns false when
    /// the turn is unknown.
    pub fn mark_viewed(&mut self, key: &SessionKey, turn_id: &str, now_ms: i64) -> bool {
        let Some(order) = self
            .sessions
            .get(key)
            .and_then(|record| record.turn_orders.iter().find(|order| order.turn_id == turn_id))
            .cloned()
        else {
            return false;
        };
        if self.viewed.get(key).is_some_and(|receipt| receipt.order >= order) {
            return true;
        }
        self.viewed.insert(
            key.clone(),
            ViewedReceipt {
                key: key.clone(),
                order,
                viewed_at_ms: now_ms,
            },
        );
        true
    }

    /// Clear pending approvals and running turns owned by a disconnected host.
    pub fn expire_source(&mut self, agent: AssistantAgentId, source_id: &str) -> bool {
        let mut changed = false;
        for (key, record) in &mut self.sessions {
            if key.agent != agent {
                continue;
            }
            let before = record.pending_approvals.len();
            record
                .pending_approvals
                .retain(|_, pending| pending.source_id != source_id);
            changed |= record.pending_approvals.len() != before;
            if let Some(turn) = &mut record.latest_turn {
                if matches!(&turn.phase, TurnPhase::Running(Some(owner)) if owner == source_id) {
                    turn.phase = TurnPhase::Disconnected;
                    changed = true;
                }
            }
        }
        changed
    }

    /// Apply one host event. Returns whether visible state may have changed.
    pub fn apply(&mut self, event: HostEvent) -> bool {
        self.apply_from_client(0, event)
    }

    /// A TUI uses one connection to report which session it has open.
    pub fn apply_from_client(&mut self, connection: u64, event: HostEvent) -> bool {
        match event {
            HostEvent::TurnStarted {
                event_id,
                key,
                turn_order,
                title,
                cwd,
                project,
                occurred_at_ms,
            } => {
                let source_id = self
                    .connection_sources
                    .get(&connection)
                    .filter(|(agent, _)| *agent == key.agent)
                    .map(|(_, source_id)| source_id.clone());
                self.apply_turn(
                    &event_id,
                    &key,
                    turn_order,
                    TurnPhase::Running(source_id),
                    (title, project, cwd),
                    occurred_at_ms,
                )
            }
            HostEvent::TurnFinished {
                event_id,
                key,
                turn_order,
                outcome,
                reply_preview,
                title,
                cwd,
                project,
                occurred_at_ms,
            } => self.apply_turn(
                &event_id,
                &key,
                turn_order,
                TurnPhase::Finished(
                    outcome,
                    reply_preview
                        .filter(|_| outcome == TurnOutcome::Replied)
                        .and_then(normalize_reply_preview),
                ),
                (title, project, cwd),
                occurred_at_ms,
            ),
            HostEvent::ApprovalRequested {
                event_id,
                key,
                source_id,
                request_id,
                occurred_at_ms,
                ..
            } => {
                let watermark = self
                    .source_last_sync_at_ms
                    .get(&(key.agent, source_id.clone()))
                    .copied();
                if watermark.is_some_and(|at| occurred_at_ms <= at)
                    || self.tombstones.contains_key(&(key.agent, request_id.clone()))
                {
                    return false;
                }
                let record = self.session_mut(&key);
                if !record.remember_event(&event_id) {
                    return false;
                }
                record.touch(occurred_at_ms);
                record.pending_approvals.insert(
                    request_id,
                    PendingApproval {
                        source_id,
                        occurred_at_ms,
                    },
                );
                true
            }
            HostEvent::ApprovalResolved {
                key,
                source_id,
                request_id,
                occurred_at_ms,
                ..
            } => {
                // Recorded even when the request is unknown: a replayed
                // request arriving after its own resolution must stay dead.
                self.add_tombstone(key.agent, request_id.clone(), source_id, occurred_at_ms);
                let Some(record) = self.sessions.get_mut(&key) else {
                    return false;
                };
                record.touch(occurred_at_ms);
                record.pending_approvals.remove(&request_id).is_some()
            }
            HostEvent::SyncPendingApprovals {
                agent,
                source_id,
                active_requests,
                snapshot_started_at_ms,
            } => {
                self.connection_sources.insert(connection, (agent, source_id.clone()));
                self.apply_sync(agent, source_id, active_requests, snapshot_started_at_ms)
            }
            HostEvent::ClientBound {
                key,
                locator,
                title,
                cwd,
                occurred_at_ms,
                ..
            } => self.bind_client(connection, key, locator, (title, cwd), occurred_at_ms),
            HostEvent::SessionReported {
                key,
                open,
                title,
                cwd,
                occurred_at_ms,
                ..
            } => {
                if !open {
                    return self.reported.remove(&key);
                }
                let record = self.session_mut(&key);
                record.set_meta(title, None, cwd);
                record.touch(occurred_at_ms);
                self.reported.insert(key);
                true
            }
            HostEvent::MetadataUpdated {
                key,
                title,
                cwd,
                project,
                ..
            } => {
                match self.sessions.get_mut(&key) {
                    Some(record) => record.set_meta(title, project, cwd),
                    None => {
                        let meta = self.pending_meta_mut(&key);
                        if title.is_some() {
                            meta.title = title;
                        }
                        if project.is_some() {
                            meta.project = project;
                        }
                        if cwd.is_some() {
                            meta.cwd = cwd;
                        }
                    }
                }
                true
            }
        }
    }

    fn apply_turn(
        &mut self,
        event_id: &str,
        key: &SessionKey,
        order: TurnOrder,
        phase: TurnPhase,
        (title, project, cwd): (Option<String>, Option<String>, Option<String>),
        occurred_at_ms: i64,
    ) -> bool {
        let record = self.session_mut(key);
        if !record.remember_event(event_id) {
            return false;
        }
        let accept = match &record.latest_turn {
            None => true,
            Some(latest) if order > latest.order => true,
            // Same turn: only a finish may replace a running state.
            Some(latest) if order == latest.order => {
                !matches!(latest.phase, TurnPhase::Finished(..)) && matches!(phase, TurnPhase::Finished(..))
            }
            // A late event for an older turn never overrides a newer one.
            Some(_) => false,
        };
        if accept {
            record.touch(occurred_at_ms);
            record.set_meta(title, project, cwd);
            record.remember_turn(&order);
            record.latest_turn = Some(TurnState {
                order,
                occurred_at_ms,
                phase,
            });
        }
        accept
    }

    fn apply_sync(
        &mut self,
        agent: AssistantAgentId,
        source_id: String,
        active_requests: Vec<PendingApprovalSnapshot>,
        snapshot_started_at_ms: i64,
    ) -> bool {
        let source = (agent, source_id.clone());
        // A snapshot older than one already applied describes a past the
        // store has moved beyond; applying it would bring back requests the
        // newer snapshot already cleared.
        if self
            .source_last_sync_at_ms
            .get(&source)
            .is_some_and(|applied| snapshot_started_at_ms < *applied)
        {
            return false;
        }
        self.source_last_sync_at_ms.insert(source, snapshot_started_at_ms);
        let watermark = snapshot_started_at_ms;

        let active_ids: HashSet<&str> = active_requests.iter().map(|r| r.request_id.as_str()).collect();
        for (key, record) in &mut self.sessions {
            if key.agent != agent {
                continue;
            }
            // Only this server's requests that predate the snapshot are
            // judged by it; anything newer arrived live and is kept.
            record.pending_approvals.retain(|request_id, pending| {
                pending.source_id != source_id
                    || pending.occurred_at_ms > snapshot_started_at_ms
                    || active_ids.contains(request_id.as_str())
            });
        }
        for request in active_requests {
            if request.key.agent != agent || self.tombstones.contains_key(&(agent, request.request_id.clone())) {
                continue;
            }
            let record = self.session_mut(&request.key);
            record.touch(request.occurred_at_ms);
            record
                .pending_approvals
                .entry(request.request_id)
                .or_insert(PendingApproval {
                    source_id: source_id.clone(),
                    occurred_at_ms: request.occurred_at_ms,
                });
        }
        // The watermark now rejects every older request from this server, so
        // its older tombstones have nothing left to guard.
        self.tombstones
            .retain(|(a, _), stone| *a != agent || stone.source_id != source_id || stone.at_ms > watermark);
        true
    }

    fn bind_client(
        &mut self,
        connection: u64,
        key: SessionKey,
        locator: SessionLocator,
        (title, cwd): (Option<String>, Option<String>),
        occurred_at_ms: i64,
    ) -> bool {
        let previous = self.clients.get(&connection);
        if previous.is_some_and(|binding| binding.occurred_at_ms > occurred_at_ms) {
            return false;
        }
        if locator == SessionLocator::None {
            return previous.is_some_and(|binding| binding.key == key) && self.disconnect_client(connection);
        }
        let opened = previous.is_none_or(|binding| binding.key != key);
        let busy = previous.is_some_and(|binding| binding.key == key && binding.busy);
        let target_changed =
            previous.is_none_or(|binding| binding.locator != locator && !binding.locator.same_tmux_binding(&locator));
        if let SessionLocator::TmuxPane {
            socket_path,
            pane_id,
            bound_at_ms,
            ..
        } = &locator
        {
            let pane = (socket_path.clone(), pane_id.clone());
            let version = (*bound_at_ms, connection);
            if self
                .pane_bound_at_ms
                .get(&pane)
                .is_some_and(|previous| *previous > version)
            {
                return false;
            }
            self.pane_bound_at_ms.insert(pane, version);
            self.clients.retain(|other, binding| {
                *other == connection
                    || !matches!(&binding.locator, SessionLocator::TmuxPane { socket_path: socket, pane_id: pane, .. }
                        if socket == socket_path && pane == pane_id)
            });
        }
        let record = self.session_mut(&key);
        let metadata_changed = title
            .as_ref()
            .is_some_and(|title| !title.is_empty() && title != &record.title)
            || cwd.as_ref().is_some_and(|cwd| Some(cwd) != record.cwd.as_ref());
        record.set_meta(title, None, cwd);
        if opened {
            record.touch(occurred_at_ms);
        }
        self.clients.insert(
            connection,
            ClientBinding {
                key,
                locator,
                occurred_at_ms,
                busy,
            },
        );
        opened || target_changed || metadata_changed
    }

    fn add_tombstone(&mut self, agent: AssistantAgentId, request_id: String, source_id: String, at_ms: i64) {
        if self.tombstones.len() >= MAX_TOMBSTONES {
            if let Some(oldest) = self
                .tombstones
                .iter()
                .min_by_key(|(_, stone)| stone.at_ms)
                .map(|(key, _)| key.clone())
            {
                self.tombstones.remove(&oldest);
            }
        }
        self.tombstones
            .insert((agent, request_id), Tombstone { source_id, at_ms });
    }

    fn pending_meta_mut(&mut self, key: &SessionKey) -> &mut PendingMeta {
        if !self.pending_meta.contains_key(key) {
            while self.pending_meta.len() >= MAX_PENDING_META {
                let Some(oldest) = self.pending_meta_order.pop_front() else {
                    break;
                };
                self.pending_meta.remove(&oldest);
            }
            self.pending_meta_order.push_back(key.clone());
        }
        self.pending_meta.entry(key.clone()).or_default()
    }

    fn session_mut(&mut self, key: &SessionKey) -> &mut SessionRecord {
        if !self.sessions.contains_key(key) {
            self.create_session(key);
        }
        self.sessions.get_mut(key).expect("session was just ensured")
    }

    fn create_session(&mut self, key: &SessionKey) -> &mut SessionRecord {
        let mut record = SessionRecord::default();
        if let Some(meta) = self.pending_meta.remove(key) {
            self.pending_meta_order.retain(|k| k != key);
            record.set_meta(meta.title, meta.project, meta.cwd);
        }
        self.sessions.entry(key.clone()).or_insert(record)
    }

    fn status<'a>(
        &self,
        key: &SessionKey,
        record: &'a SessionRecord,
        busy: bool,
    ) -> (AssistantStatus, Option<&'a TurnState>) {
        if !record.pending_approvals.is_empty() {
            // While waiting on approval, clicking only returns to the host and
            // must not clear any earlier turn's unread receipt.
            return (AssistantStatus::NeedsApproval, None);
        }
        if let Some(
            turn @ TurnState {
                phase: TurnPhase::Finished(outcome, _),
                order,
                ..
            },
        ) = &record.latest_turn
        {
            if self.viewed.get(key).is_none_or(|receipt| receipt.order < *order) {
                let status = match outcome {
                    TurnOutcome::Replied => AssistantStatus::Replied,
                    TurnOutcome::Failed => AssistantStatus::Failed,
                    TurnOutcome::Interrupted => AssistantStatus::Interrupted,
                };
                return (status, Some(turn));
            }
        }
        let status = if busy || matches!(&record.latest_turn, Some(turn) if matches!(turn.phase, TurnPhase::Running(_)))
        {
            AssistantStatus::Working
        } else {
            AssistantStatus::Recent
        };
        (status, None)
    }

    pub fn snapshot(&self) -> AssistantSnapshot {
        let open: HashSet<&SessionKey> = self
            .clients
            .values()
            .map(|binding| &binding.key)
            .chain(&self.reported)
            .collect();
        let jumpable: HashSet<&SessionKey> = self
            .clients
            .values()
            .filter(|binding| binding.locator.is_terminal())
            .map(|binding| &binding.key)
            .collect();
        let busy: HashSet<&SessionKey> = self
            .clients
            .values()
            .filter(|binding| binding.busy)
            .map(|binding| &binding.key)
            .collect();
        let agents = AGENT_SPECS
            .iter()
            .map(|spec| {
                let mut sessions: Vec<AssistantSession> = self
                    .sessions
                    .iter()
                    .filter(|(key, _)| key.agent == spec.id)
                    .filter_map(|(key, record)| {
                        let (status, unread) = self.status(key, record, busy.contains(key));
                        let needs_client = match status {
                            AssistantStatus::Recent => true,
                            AssistantStatus::Working => !matches!(
                                &record.latest_turn,
                                Some(TurnState {
                                    phase: TurnPhase::Running(Some(_)),
                                    ..
                                })
                            ),
                            _ => false,
                        };
                        if needs_client && !open.contains(key) {
                            return None;
                        }
                        Some(AssistantSession {
                            agent: key.agent,
                            session_id: key.session_id.clone(),
                            title: record.title.clone(),
                            project: project_label(&record.project, record.cwd.as_deref()),
                            status,
                            last_activity_at_ms: unread.map_or(record.last_activity_at_ms, |turn| turn.occurred_at_ms),
                            unread_turn_id: unread.map(|turn| turn.order.turn_id.clone()),
                            reply_preview: unread.and_then(|turn| match &turn.phase {
                                TurnPhase::Finished(_, preview) => preview.clone(),
                                _ => None,
                            }),
                            pending_approvals: record.pending_approvals.len() as u32,
                            can_jump: jumpable.contains(key) || self.codex_thread(key).is_some(),
                        })
                    })
                    .collect();
                sessions.sort_by(|a, b| {
                    a.status
                        .rank()
                        .cmp(&b.status.rank())
                        .then(b.last_activity_at_ms.cmp(&a.last_activity_at_ms))
                        .then(a.session_id.cmp(&b.session_id))
                });
                let pending_sessions = sessions.iter().filter(|s| s.pending_approvals > 0).count() as u32;
                sessions.truncate(MAX_SESSIONS_PER_AGENT);
                AssistantAgent {
                    agent: spec.id,
                    display_name: spec.display_name.to_string(),
                    quota_provider: spec.quota,
                    live: spec.live,
                    pending_sessions,
                    sessions,
                }
            })
            .collect();
        AssistantSnapshot { agents }
    }
}

fn project_label(project: &str, cwd: Option<&str>) -> String {
    let source = if project.is_empty() { cwd.unwrap_or("") } else { project };
    source
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(source)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::types::ApprovalOutcome;

    const SRC: &str = "server-a";

    fn key(id: &str) -> SessionKey {
        SessionKey {
            agent: AssistantAgentId::Opencode,
            session_id: id.to_string(),
        }
    }

    fn order(at: i64, turn: &str) -> TurnOrder {
        TurnOrder {
            host_started_at_ms: at,
            turn_id: turn.to_string(),
        }
    }

    fn started(session: &str, at: i64, turn: &str) -> HostEvent {
        HostEvent::TurnStarted {
            event_id: format!("start-{session}-{turn}"),
            key: key(session),
            turn_order: order(at, turn),
            title: Some(format!("title {session}")),
            cwd: None,
            project: Some("/work/shared-project".to_string()),
            occurred_at_ms: at,
        }
    }

    fn finished(session: &str, at: i64, turn: &str) -> HostEvent {
        HostEvent::TurnFinished {
            event_id: format!("finish-{session}-{turn}"),
            key: key(session),
            turn_order: order(at, turn),
            outcome: TurnOutcome::Replied,
            reply_preview: None,
            title: None,
            cwd: None,
            project: None,
            occurred_at_ms: at + 5,
        }
    }

    fn requested(session: &str, source: &str, request: &str, at: i64) -> HostEvent {
        HostEvent::ApprovalRequested {
            event_id: format!("ask-{request}-{at}"),
            key: key(session),
            source_id: source.to_string(),
            request_id: request.to_string(),
            summary: String::new(),
            subagent_session_id: None,
            occurred_at_ms: at,
        }
    }

    fn resolved(session: &str, source: &str, request: &str, at: i64) -> HostEvent {
        HostEvent::ApprovalResolved {
            event_id: format!("done-{request}"),
            key: key(session),
            source_id: source.to_string(),
            request_id: request.to_string(),
            outcome: ApprovalOutcome::Approved,
            occurred_at_ms: at,
        }
    }

    fn sync(source: &str, active: &[(&str, &str, i64)], at: i64) -> HostEvent {
        HostEvent::SyncPendingApprovals {
            agent: AssistantAgentId::Opencode,
            source_id: source.to_string(),
            active_requests: active
                .iter()
                .map(|(session, request, occurred)| PendingApprovalSnapshot {
                    key: key(session),
                    request_id: request.to_string(),
                    summary: String::new(),
                    subagent_session_id: None,
                    occurred_at_ms: *occurred,
                })
                .collect(),
            snapshot_started_at_ms: at,
        }
    }

    fn opencode(store: &AssistantStore) -> AssistantAgent {
        store
            .snapshot()
            .agents
            .into_iter()
            .find(|a| a.agent == AssistantAgentId::Opencode)
            .unwrap()
    }

    fn row(store: &AssistantStore, session: &str) -> AssistantSession {
        opencode(store)
            .sessions
            .into_iter()
            .find(|s| s.session_id == session)
            .unwrap_or_else(|| panic!("no row for {session}"))
    }

    #[test]
    fn an_open_conversation_appears_before_the_first_turn() {
        let mut store = AssistantStore::new();
        store.apply(HostEvent::MetadataUpdated {
            event_id: "m1".to_string(),
            key: key("s1"),
            title: Some("Named early".to_string()),
            cwd: None,
            project: None,
            occurred_at_ms: 1,
        });
        assert!(opencode(&store).sessions.is_empty());

        store.apply_from_client(1, bound("s1", "%3"));
        let session = row(&store, "s1");
        assert_eq!(session.title, "Named early");
        assert!(session.can_jump);
        assert_eq!(session.status, AssistantStatus::Recent);
    }

    #[test]
    fn closing_one_client_keeps_the_other_client_for_the_same_session() {
        let mut store = AssistantStore::new();
        store.apply_from_client(1, bound_at("s1", "%1", 100));
        store.apply_from_client(2, bound_at("s1", "%2", 200));
        store.apply_from_client(
            1,
            HostEvent::ClientBound {
                event_id: "closed".to_string(),
                key: key("s1"),
                locator: SessionLocator::None,
                title: None,
                cwd: None,
                occurred_at_ms: 300,
            },
        );
        assert!(matches!(
            store.locator(&key("s1")),
            Some(SessionLocator::TmuxPane { pane_id, .. }) if pane_id == "%2"
        ));
        assert!(!store.disconnect_client(1));
        assert!(store.disconnect_client(2));
        assert!(opencode(&store).sessions.is_empty());
    }

    #[test]
    fn closing_a_client_preserves_its_unread_outcome_until_viewed() {
        let mut store = AssistantStore::new();
        store.apply_from_client(
            1,
            HostEvent::ClientBound {
                event_id: "opened".to_string(),
                key: key("s1"),
                locator: SessionLocator::Attached,
                title: Some("Open outside tmux".to_string()),
                cwd: None,
                occurred_at_ms: 10,
            },
        );
        assert_eq!(row(&store, "s1").title, "Open outside tmux");
        assert!(!row(&store, "s1").can_jump);
        store.apply(started("s1", 11, "t1"));
        store.apply(finished("s1", 11, "t1"));
        store.disconnect_client(1);
        assert_eq!(row(&store, "s1").status, AssistantStatus::Replied);
        store.mark_viewed(&key("s1"), "t1", 20);
        assert!(opencode(&store).sessions.is_empty());
    }

    #[test]
    fn a_background_turn_stays_visible_until_its_own_host_expires() {
        let mut store = AssistantStore::new();
        store.apply_from_client(1, bound_at("s1", "%1", 1));
        store.apply_from_client(2, sync("server-a", &[], 2));
        store.apply_from_client(2, started("s1", 3, "t1"));
        store.apply_from_client(1, bound_at("s2", "%1", 4));

        let background = row(&store, "s1");
        assert_eq!(background.status, AssistantStatus::Working);
        assert!(!background.can_jump);
        assert_eq!(row(&store, "s2").status, AssistantStatus::Recent);

        store.apply_from_client(3, sync("server-b", &[], 5));
        store.apply_from_client(3, started("s3", 6, "t3"));
        store.disconnect_client(2);
        assert_eq!(row(&store, "s1").status, AssistantStatus::Working);

        assert!(store.expire_source(AssistantAgentId::Opencode, "server-a"));
        assert!(opencode(&store).sessions.iter().all(|row| row.session_id != "s1"));
        assert_eq!(row(&store, "s3").status, AssistantStatus::Working);

        store.apply_from_client(4, sync("server-a", &[], 8));
        store.apply_from_client(4, finished("s1", 3, "t1"));
        assert_eq!(row(&store, "s1").status, AssistantStatus::Replied);
    }

    fn codex_key() -> SessionKey {
        SessionKey {
            agent: AssistantAgentId::Codex,
            session_id: "01a2323a-c5da-71c3-adce-b6ad3925de5c".to_string(),
        }
    }

    fn codex_reported(open: bool, at: i64) -> HostEvent {
        HostEvent::SessionReported {
            event_id: format!("report-{open}-{at}"),
            key: codex_key(),
            open,
            title: Some("Codex thread".to_string()),
            cwd: Some("/work/app".to_string()),
            occurred_at_ms: at,
        }
    }

    fn codex_turn(at: i64, finished: bool) -> HostEvent {
        let turn_order = order(1_000, "t1");
        if finished {
            HostEvent::TurnFinished {
                event_id: "codex-finish".to_string(),
                key: codex_key(),
                turn_order,
                outcome: TurnOutcome::Replied,
                reply_preview: None,
                title: None,
                cwd: None,
                project: None,
                occurred_at_ms: at,
            }
        } else {
            HostEvent::TurnStarted {
                event_id: "codex-start".to_string(),
                key: codex_key(),
                turn_order,
                title: None,
                cwd: None,
                project: None,
                occurred_at_ms: at,
            }
        }
    }

    fn codex_row(store: &AssistantStore) -> Option<AssistantSession> {
        store.snapshot().agents[0].sessions.first().cloned()
    }

    #[test]
    fn a_hook_reported_session_is_listed_without_any_connection() {
        let mut store = AssistantStore::new();
        // Each hook is its own short-lived connection.
        store.apply_from_client(7, codex_reported(true, 1_000));
        store.disconnect_client(7);
        let row = codex_row(&store).unwrap();
        assert!(row.can_jump, "a codex row jumps by its thread id");
        assert_eq!(
            store.locator(&codex_key()),
            Some(SessionLocator::CodexThread {
                thread_id: codex_key().session_id
            })
        );
        assert_eq!(row.status, AssistantStatus::Recent);
        assert_eq!((row.title.as_str(), row.project.as_str()), ("Codex thread", "app"));

        store.apply_from_client(8, codex_turn(2_000, false));
        store.disconnect_client(8);
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Working);

        store.apply_from_client(9, codex_turn(9_000, true));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Replied);
    }

    #[test]
    fn hook_reports_expire_by_activity_and_end_when_the_host_says_so() {
        let mut store = AssistantStore::new();
        store.apply(codex_reported(true, 1_000));
        assert!(!store.expire_reports(1_000 + REPORT_IDLE_TTL_MS));
        assert!(store.expire_reports(1_001 + REPORT_IDLE_TTL_MS));
        assert!(codex_row(&store).is_none(), "an idle report goes stale");

        // A running turn gets the longer limit, then stops counting as running.
        store.apply(codex_reported(true, 2_000));
        store.apply(codex_turn(2_000, false));
        assert!(!store.expire_reports(2_001 + REPORT_IDLE_TTL_MS));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Working);
        assert!(store.expire_reports(2_001 + REPORT_RUNNING_TTL_MS));
        assert!(codex_row(&store).is_none());

        // A finish that arrives late still surfaces as unread.
        store.apply(codex_turn(3_000, true));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Replied);

        // Viewed, then the host reports the session ended: the row leaves.
        store.apply(codex_reported(true, 4_000));
        assert!(store.mark_viewed(&codex_key(), "t1", 4_500));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Recent);
        assert!(store.apply(codex_reported(false, 5_000)));
        assert!(codex_row(&store).is_none());
    }

    fn bound(session: &str, pane: &str) -> HostEvent {
        bound_at(session, pane, 1)
    }

    fn bound_at(session: &str, pane: &str, at: i64) -> HostEvent {
        HostEvent::ClientBound {
            event_id: format!("bind-{session}-{pane}-{at}"),
            key: key(session),
            locator: SessionLocator::TmuxPane {
                socket_path: None,
                pane_id: pane.to_string(),
                client_pid: 1,
                client_tty: None,
                host_bundle_id: None,
                host_pid: None,
                host_window_id: None,
                host_terminal_id: None,
                bound_at_ms: at,
            },
            title: None,
            cwd: None,
            occurred_at_ms: at,
        }
    }

    #[test]
    fn a_replayed_older_binding_cannot_take_a_pane_back() {
        let mut store = AssistantStore::new();
        store.apply(started("s1", 10, "a"));
        store.apply(started("s2", 11, "b"));
        store.apply(bound_at("s1", "%1", 100));
        store.apply(bound_at("s2", "%1", 200));
        // The pane switched from s1 to s2; s1's old binding arrives again.
        assert!(!store.apply(bound_at("s1", "%1", 100)));
        assert!(opencode(&store).sessions.iter().all(|row| row.session_id != "s1"));
        assert!(row(&store, "s2").can_jump);
    }

    #[test]
    fn a_replayed_older_binding_cannot_move_a_session_back_to_its_old_pane() {
        let mut store = AssistantStore::new();
        store.apply(started("s1", 10, "a"));
        store.apply(bound_at("s1", "%1", 100));
        store.apply(bound_at("s1", "%2", 200));
        assert!(!store.apply(bound_at("s1", "%1", 100)));
        assert!(matches!(
            store.locator(&key("s1")),
            Some(SessionLocator::TmuxPane { pane_id, .. }) if pane_id == "%2"
        ));
    }

    #[test]
    fn an_older_snapshot_arriving_late_changes_nothing() {
        let mut store = AssistantStore::new();
        store.apply(sync(SRC, &[("s1", "r1", 40)], 100));
        assert_eq!(opencode(&store).pending_sessions, 1);
        store.apply(sync(SRC, &[], 300));
        assert_eq!(opencode(&store).pending_sessions, 0);
        // The snapshot taken at 200 still lists r1; it is out of date.
        assert!(!store.apply(sync(SRC, &[("s1", "r1", 40)], 200)));
        assert_eq!(opencode(&store).pending_sessions, 0);
        // The watermark did not move back either.
        assert!(!store.apply(requested("s1", SRC, "r2", 250)));
    }

    #[test]
    fn a_pane_that_switches_session_unbinds_the_old_one() {
        let mut store = AssistantStore::new();
        store.apply(started("s1", 10, "a"));
        store.apply(started("s2", 11, "b"));
        store.apply(bound("s1", "%1"));
        assert!(row(&store, "s1").can_jump);
        store.apply(bound("s2", "%1"));
        assert!(opencode(&store).sessions.iter().all(|row| row.session_id != "s1"));
        assert!(row(&store, "s2").can_jump);
    }

    #[test]
    fn duplicate_events_are_idempotent() {
        let mut store = AssistantStore::new();
        assert!(store.apply(requested("s1", SRC, "r1", 10)));
        assert!(!store.apply(requested("s1", SRC, "r1", 10)));
        assert_eq!(row(&store, "s1").pending_approvals, 1);
    }

    fn reply_frame(at: i64, outcome: &str, preview: &str) -> HostEvent {
        let frame = serde_json::json!({
            "v": 1, "type": "turnFinished", "eventId": format!("reply-{at}"),
            "key": {"agent":"opencode", "sessionId":"s1"},
            "turnOrder":{"hostStartedAtMs":at, "turnId":format!("t{at}")},
            "outcome":outcome, "occurredAtMs":at + 5, "replyPreview":preview
        });
        crate::assistant::parse_frame(&frame.to_string()).unwrap()
    }

    #[test]
    fn reply_preview_tracks_only_the_current_unread_turn() {
        let mut store = AssistantStore::new();
        store.apply_from_client(1, bound("s1", "%1"));
        store.apply(reply_frame(10, "replied", "first"));
        store.apply(reply_frame(30, "replied", "  检查完成\n 全部通过  "));
        store.apply(reply_frame(20, "replied", "late"));
        store.apply(reply_frame(30, "replied", "duplicate"));
        assert!(store.mark_viewed(&key("s1"), "t10", 40));
        let snapshot = serde_json::to_value(row(&store, "s1")).unwrap();
        assert_eq!(snapshot["unreadTurnId"], "t30");
        assert_eq!(snapshot["replyPreview"], "检查完成 全部通过");
        assert!(store.mark_viewed(&key("s1"), "t30", 41));
        assert!(serde_json::to_value(row(&store, "s1"))
            .unwrap()
            .get("replyPreview")
            .is_none());
        store.apply(reply_frame(50, "replied", "third"));
        store.apply(started("s1", 60, "t60"));
        assert!(serde_json::to_value(row(&store, "s1"))
            .unwrap()
            .get("replyPreview")
            .is_none());
    }

    #[test]
    fn reporting_presence_does_not_make_an_unread_reply_newer() {
        let mut store = AssistantStore::new();
        store.apply(codex_turn(1_100, true));
        store.apply(codex_reported(true, 5_000));
        assert_eq!(codex_row(&store).unwrap().last_activity_at_ms, 1_100);
        assert!(store.mark_viewed(&codex_key(), "t1", 6_000));
        assert_eq!(codex_row(&store).unwrap().last_activity_at_ms, 5_000);
    }

    #[test]
    fn reply_preview_is_bounded_and_never_reuses_a_previous_reply() {
        let mut store = AssistantStore::new();
        store.apply(reply_frame(10, "replied", &"🦀".repeat(200)));
        assert_eq!(
            serde_json::to_value(row(&store, "s1")).unwrap()["replyPreview"],
            "🦀".repeat(180)
        );
        for event in [
            finished("s1", 20, "old-plugin"),
            reply_frame(30, "replied", " \n "),
            reply_frame(40, "failed", "private error"),
            reply_frame(50, "interrupted", "partial output"),
        ] {
            assert!(store.apply(event));
            assert!(serde_json::to_value(row(&store, "s1"))
                .unwrap()
                .get("replyPreview")
                .is_none());
        }
    }

    #[test]
    fn late_older_turn_never_overrides_newer_turn() {
        let mut store = AssistantStore::new();
        store.apply_from_client(1, bound("s1", "%1"));
        store.apply(started("s1", 200, "t2"));
        store.apply(started("s1", 100, "t1"));
        assert_eq!(row(&store, "s1").status, AssistantStatus::Working);
        store.apply(finished("s1", 100, "t1"));
        assert_eq!(
            row(&store, "s1").status,
            AssistantStatus::Working,
            "turn 1 finishing late must not mark the session replied while turn 2 runs"
        );
        store.apply(finished("s1", 200, "t2"));
        let row = row(&store, "s1");
        assert_eq!(row.status, AssistantStatus::Replied);
        assert_eq!(row.unread_turn_id.as_deref(), Some("t2"));
    }

    #[test]
    fn viewing_the_clicked_turn_leaves_a_newer_turn_unread() {
        let mut store = AssistantStore::new();
        store.apply_from_client(1, bound("s1", "%1"));
        store.apply(started("s1", 100, "t1"));
        store.apply(finished("s1", 100, "t1"));
        let clicked = row(&store, "s1").unread_turn_id.unwrap();
        // Turn 2 finishes while the jump for turn 1 is in flight.
        store.apply(started("s1", 200, "t2"));
        store.apply(finished("s1", 200, "t2"));
        assert!(store.mark_viewed(&key("s1"), &clicked, 300));
        let row = row(&store, "s1");
        assert_eq!(row.status, AssistantStatus::Replied);
        assert_eq!(row.unread_turn_id.as_deref(), Some("t2"));

        assert!(store.mark_viewed(&key("s1"), "t2", 310));
        assert_eq!(self::row(&store, "s1").status, AssistantStatus::Recent);
        // An older receipt never moves the newer one back.
        assert!(store.mark_viewed(&key("s1"), "t1", 320));
        assert_eq!(self::row(&store, "s1").status, AssistantStatus::Recent);
        assert!(!store.mark_viewed(&key("s1"), "unknown", 330));
    }

    #[test]
    fn sessions_in_one_project_stay_independent_and_sort_by_attention() {
        let mut store = AssistantStore::new();
        store.apply_from_client(1, bound("s1", "%1"));
        store.apply(started("s1", 100, "a"));
        store.apply_from_client(2, bound("s2", "%2"));
        store.apply(started("s2", 110, "b"));
        store.apply(finished("s2", 110, "b"));
        assert_eq!(row(&store, "s1").status, AssistantStatus::Working);
        assert_eq!(row(&store, "s2").status, AssistantStatus::Replied);
        assert_eq!(row(&store, "s2").project, "shared-project");

        store.apply(started("s3", 50, "c"));
        store.apply(requested("s3", SRC, "r1", 60));
        let agent = opencode(&store);
        let ids: Vec<&str> = agent.sessions.iter().map(|s| s.session_id.as_str()).collect();
        assert_eq!(ids, ["s3", "s2", "s1"]);
        assert_eq!(agent.pending_sessions, 1);

        store.mark_viewed(&key("s2"), "b", 500);
        assert_eq!(row(&store, "s1").status, AssistantStatus::Working);
        assert_eq!(row(&store, "s3").status, AssistantStatus::NeedsApproval);
    }

    #[test]
    fn badge_counts_sessions_and_only_the_host_clears_it() {
        let mut store = AssistantStore::new();
        store.apply(requested("s1", SRC, "r1", 10));
        store.apply(requested("s1", SRC, "r2", 11));
        store.apply(requested("s2", SRC, "r3", 12));
        assert_eq!(opencode(&store).pending_sessions, 2);
        store.apply(resolved("s1", SRC, "r1", 20));
        assert_eq!(opencode(&store).pending_sessions, 2);
        store.apply(resolved("s1", SRC, "r2", 21));
        assert_eq!(opencode(&store).pending_sessions, 1);
        assert_eq!(row(&store, "s2").status, AssistantStatus::NeedsApproval);
    }

    #[test]
    fn resolved_request_replayed_later_stays_dead() {
        let mut store = AssistantStore::new();
        store.apply(started("s1", 1, "t"));
        store.apply(resolved("s1", SRC, "r1", 20));
        store.apply(requested("s1", SRC, "r1", 10));
        assert_eq!(opencode(&store).pending_sessions, 0);
    }

    #[test]
    fn sync_keeps_live_requests_newer_than_the_snapshot() {
        let mut store = AssistantStore::new();
        store.apply(requested("s1", SRC, "old", 10));
        store.apply(requested("s2", SRC, "live", 150));
        // Snapshot started at 100, saw nothing pending, applied after "live".
        store.apply(sync(SRC, &[], 100));
        assert!(opencode(&store).sessions.iter().all(|row| row.session_id != "s1"));
        assert_eq!(row(&store, "s2").pending_approvals, 1);
    }

    #[test]
    fn sync_restores_pending_and_rejects_pre_sync_replays_on_new_sessions() {
        let mut store = AssistantStore::new();
        store.apply(sync(SRC, &[("s1", "r1", 40)], 100));
        assert_eq!(opencode(&store).pending_sessions, 1);
        // A replay older than the snapshot for a session created afterwards.
        assert!(!store.apply(requested("s9", SRC, "r-stale", 90)));
        assert!(opencode(&store).sessions.iter().all(|s| s.session_id != "s9"));

        // Still rejected after the tombstone for r1 has been pruned by a
        // later sync: the watermark alone holds the line.
        store.apply(resolved("s1", SRC, "r1", 120));
        store.apply(sync(SRC, &[], 200));
        assert!(store.tombstones.is_empty());
        assert!(!store.apply(requested("s1", SRC, "r1", 40)));
        assert_eq!(opencode(&store).pending_sessions, 0);
    }

    #[test]
    fn sync_skips_requests_resolved_live_after_the_snapshot_started() {
        let mut store = AssistantStore::new();
        store.apply(requested("s1", SRC, "r1", 10));
        store.apply(resolved("s1", SRC, "r1", 120));
        store.apply(sync(SRC, &[("s1", "r1", 10)], 100));
        assert_eq!(opencode(&store).pending_sessions, 0);
    }

    #[test]
    fn one_servers_snapshot_never_touches_another_servers_requests() {
        let mut store = AssistantStore::new();
        store.apply(requested("s1", "server-a", "ra", 10));
        store.apply(requested("s2", "server-b", "rb", 11));
        store.apply(sync("server-a", &[], 100));
        assert!(opencode(&store).sessions.iter().all(|row| row.session_id != "s1"));
        assert_eq!(row(&store, "s2").pending_approvals, 1);
        // Server B's own watermark is unset, so its older requests still land.
        assert!(store.apply(requested("s3", "server-b", "rc", 50)));
    }

    #[test]
    fn a_vanished_servers_requests_expire() {
        let mut store = AssistantStore::new();
        store.apply(requested("s1", "server-a", "ra", 10));
        store.apply(requested("s2", "server-b", "rb", 11));
        assert!(store.expire_source(AssistantAgentId::Opencode, "server-a"));
        assert_eq!(opencode(&store).pending_sessions, 1);
        assert!(!store.expire_source(AssistantAgentId::Opencode, "server-a"));
    }

    #[test]
    fn historical_records_do_not_create_open_rows_or_jump_targets() {
        let mut store = AssistantStore::new();
        let codex = SessionKey {
            agent: AssistantAgentId::Codex,
            session_id: "019ef288-07c5-7000-8000-000000000000".to_string(),
        };
        store.seed(vec![
            SeedRow {
                key: key("s1"),
                title: "History".to_string(),
                project: "/p".to_string(),
                ended_at_ms: 1,
            },
            SeedRow {
                key: codex.clone(),
                title: "Codex history".to_string(),
                project: "/work/app/".to_string(),
                ended_at_ms: 5,
            },
        ]);
        assert!(store.snapshot().agents.iter().all(|agent| agent.sessions.is_empty()));
        assert!(store.locator(&codex).is_none());
        store.apply_from_client(1, bound("s1", "%1"));
        assert_eq!(row(&store, "s1").title, "History");
    }

    #[test]
    fn viewed_receipts_survive_a_restart() {
        let mut store = AssistantStore::new();
        store.apply(started("s1", 100, "t1"));
        store.apply(finished("s1", 100, "t1"));
        store.mark_viewed(&key("s1"), "t1", 200);
        let receipts = store.viewed_receipts();

        let mut restarted = AssistantStore::new();
        restarted.restore_viewed(receipts);
        // The host replays the finished turn after restart.
        restarted.apply(started("s1", 100, "t1"));
        restarted.apply(finished("s1", 100, "t1"));
        assert!(opencode(&restarted).sessions.is_empty());
    }

    #[test]
    fn reducer_handles_ten_thousand_events_quickly() {
        let mut store = AssistantStore::new();
        let events: Vec<HostEvent> = (0..10_000)
            .map(|i| {
                let session = format!("s{}", i % 200);
                let turn = format!("t{:05}", i / 400);
                if i % 2 == 0 {
                    HostEvent::TurnStarted {
                        event_id: format!("e{i}"),
                        key: key(&session),
                        turn_order: order(i as i64, &turn),
                        title: None,
                        cwd: None,
                        project: None,
                        occurred_at_ms: i as i64,
                    }
                } else {
                    HostEvent::TurnFinished {
                        event_id: format!("e{i}"),
                        key: key(&session),
                        turn_order: order(i as i64 - 1, &turn),
                        outcome: TurnOutcome::Replied,
                        reply_preview: None,
                        title: None,
                        cwd: None,
                        project: None,
                        occurred_at_ms: i as i64,
                    }
                }
            })
            .collect();
        let start = std::time::Instant::now();
        for event in events {
            store.apply(event);
        }
        let elapsed = start.elapsed();
        assert_eq!(store.sessions.len(), 200);
        // The budget is for optimized builds; debug builds only report.
        if !cfg!(debug_assertions) {
            assert!(elapsed.as_millis() <= 50, "reducer took {elapsed:?}");
        }
    }

    #[test]
    fn needs_approval_hides_earlier_unread_turn_until_resolved() {
        let mut store = AssistantStore::new();
        store.apply(started("s1", 10, "t1"));
        store.apply(finished("s1", 10, "t1"));
        assert_eq!(row(&store, "s1").unread_turn_id.as_deref(), Some("t1"));

        store.apply(requested("s1", SRC, "req-1", 20));
        let approval_row = row(&store, "s1");
        assert_eq!(approval_row.status, AssistantStatus::NeedsApproval);
        assert_eq!(
            approval_row.unread_turn_id, None,
            "clicking NeedsApproval must not clear an earlier turn's unread receipt"
        );

        store.apply(resolved("s1", SRC, "req-1", 25));
        let after = row(&store, "s1");
        assert_eq!(after.status, AssistantStatus::Replied);
        assert_eq!(after.unread_turn_id.as_deref(), Some("t1"));
    }

    #[test]
    fn pending_metadata_evicts_only_the_oldest_entry() {
        let mut store = AssistantStore::new();
        for i in 0..=MAX_PENDING_META {
            let id = format!("idle-{i}");
            store.apply(HostEvent::MetadataUpdated {
                event_id: id.clone(),
                key: key(&id),
                title: Some(id),
                cwd: None,
                project: None,
                occurred_at_ms: i as i64,
            });
        }
        store.apply_from_client(1, bound("idle-0", "%1"));
        store.apply_from_client(2, bound("idle-1", "%2"));
        assert!(row(&store, "idle-0").title.is_empty());
        assert_eq!(row(&store, "idle-1").title, "idle-1");
    }
}
