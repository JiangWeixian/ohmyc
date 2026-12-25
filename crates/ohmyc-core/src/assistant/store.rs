//! In-memory assistant state and the reducer that applies host events to it.
//! Pure: no I/O, no clock. Status is always derived from the record, never
//! stored beside it.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::mapping::{AssistantAgentId, AGENT_SPECS};
use super::types::{
    is_antigravity_session_id, is_codex_thread_id, AssistantAgent, AssistantSession, AssistantSnapshot,
    AssistantStatus, HostEvent, PendingApprovalSnapshot, SessionKey, SessionLocator, TurnOrder, TurnOutcome,
};

/// Event ids remembered per session for replay dedup.
const SEEN_EVENTS_PER_SESSION: usize = 128;
/// Turns remembered per session so a clicked turn id resolves to its order.
const TURNS_PER_SESSION: usize = 16;
/// Early metadata and close reports held before a session appears.
const MAX_PENDING_SESSIONS: usize = 256;
const MAX_TOMBSTONES: usize = 1024;
/// Idle rows shown per agent, in addition to all active and unread sessions.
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
    /// First Desktop poll without busy evidence for this Antigravity turn.
    missing_busy_since_ms: Option<i64>,
}

impl TurnState {
    // A queued input or a late hook for the same turn cannot acknowledge a reply.
    fn acknowledged_by(&self, submitted: &TurnOrder) -> bool {
        matches!(self.phase, TurnPhase::Finished(..))
            && self.order.turn_id != submitted.turn_id
            && self.order.host_started_at_ms < submitted.host_started_at_ms
            && self.occurred_at_ms < submitted.host_started_at_ms
    }
}

/// Request ids are local to the source and session.
type ApprovalId = (String, String); // (source_id, request_id)

#[derive(Debug, Clone, Default)]
struct MetadataField {
    value: String,
    // An explicit metadata update wins a tie with incidental host metadata.
    version: Option<(i64, bool)>,
}

impl MetadataField {
    fn update(&mut self, value: Option<String>, version: (i64, bool)) -> bool {
        let Some(value) = value.filter(|v| !v.trim().is_empty()) else {
            return false;
        };
        if self.version.is_some_and(|prev| prev > version) {
            return false;
        }
        self.version = Some(version);
        if self.value == value {
            return false;
        }
        self.value = value;
        true
    }
}

#[derive(Debug, Clone, Default)]
struct SessionRecord {
    pending_approvals: BTreeMap<ApprovalId, i64>,
    turn_orders: VecDeque<TurnOrder>,
    latest_turn: Option<TurnState>,
    // Each Antigravity side question has its own step counter and viewed receipt.
    side_turns: BTreeMap<SessionKey, TurnState>,
    title: MetadataField,
    project: MetadataField,
    cwd: MetadataField,
    closed_at_ms: Option<i64>,
    last_activity_at_ms: i64,
    seen_events: VecDeque<(Option<String>, String)>,
}

fn side_key(key: &SessionKey, order: &TurnOrder) -> Option<SessionKey> {
    if key.agent != AssistantAgentId::Antigravity {
        return None;
    }
    let (id, _) = order.turn_id.strip_prefix("btw:")?.split_once(":step:")?;
    (id != key.session_id && is_antigravity_session_id(id)).then(|| SessionKey {
        agent: key.agent,
        session_id: id.to_owned(),
    })
}

impl SessionRecord {
    fn working(&self) -> bool {
        self.latest_turn
            .iter()
            .chain(self.side_turns.values())
            .any(|turn| matches!(turn.phase, TurnPhase::Running(_)))
    }

    /// Returns false when this event id was already applied.
    fn remember_event(&mut self, source: Option<&str>, event_id: &str) -> bool {
        if self
            .seen_events
            .iter()
            .any(|(owner, seen)| owner.as_deref() == source && seen == event_id)
        {
            return false;
        }
        if self.seen_events.len() == SEEN_EVENTS_PER_SESSION {
            self.seen_events.pop_front();
        }
        self.seen_events
            .push_back((source.map(str::to_owned), event_id.to_string()));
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

    fn set_meta(
        &mut self,
        title: Option<String>,
        project: Option<String>,
        cwd: Option<String>,
        version: (i64, bool),
    ) -> bool {
        let mut changed = self.title.update(title, version);
        changed |= self.project.update(project, version);
        changed |= self.cwd.update(cwd, version);
        changed
    }

    fn close_report(&mut self, at_ms: i64) {
        self.closed_at_ms = Some(at_ms);
        if let Some(turn) = &mut self.latest_turn {
            if matches!(turn.phase, TurnPhase::Running(None)) && turn.occurred_at_ms <= at_ms {
                turn.phase = TurnPhase::Disconnected;
            }
        }
    }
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

impl ClientBinding {
    fn can_jump(&self) -> bool {
        match self.locator {
            SessionLocator::TmuxPane { .. } => self.key.agent != AssistantAgentId::Antigravity,
            SessionLocator::GhosttyTerminal { .. } => self.key.agent == AssistantAgentId::Claude,
            SessionLocator::Attached => {
                self.key.agent == AssistantAgentId::Antigravity && is_antigravity_session_id(&self.key.session_id)
            }
            SessionLocator::CodexThread { .. } | SessionLocator::None => false,
        }
    }
}

#[derive(Debug, Default)]
pub struct AssistantStore {
    sessions: HashMap<SessionKey, SessionRecord>,
    pending: HashMap<SessionKey, SessionRecord>,
    pending_order: VecDeque<SessionKey>,
    connection_sources: HashMap<u64, (AssistantAgentId, String)>,
    source_last_sync_at_ms: HashMap<(AssistantAgentId, String), i64>,
    /// Recently closed request IDs outlive their source's sync watermark.
    tombstones: HashMap<(SessionKey, ApprovalId), i64>,
    viewed: HashMap<SessionKey, ViewedReceipt>,
    /// Newest binding time seen per tmux pane, kept even after the pane
    /// moves on, so a replayed older binding cannot take the pane back.
    pane_bound_at_ms: HashMap<(Option<String>, String), (i64, u64)>,
    clients: HashMap<u64, ClientBinding>,
    antigravity_running: bool,
    t3_connected: bool,
    /// Sessions a hook-based host reported open. Unlike `clients`, nothing
    /// disconnects to end these; `expire_reports` does.
    reported: HashMap<SessionKey, i64>,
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
            record.set_meta(Some(row.title), Some(row.project), None, (row.ended_at_ms, false));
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

    /// A tab switch can release a lock even well into a turn. Allow a short
    /// gap in busy evidence while Desktop runs. Only Stop can signal a reply.
    pub fn sync_antigravity(&mut self, running: bool, now_ms: i64) -> bool {
        const BUSY_GRACE_MS: i64 = 30_000;
        let mut changed = std::mem::replace(&mut self.antigravity_running, running) != running;
        for (key, record) in &mut self.sessions {
            if key.agent != AssistantAgentId::Antigravity {
                continue;
            }
            for turn in record.latest_turn.iter_mut().chain(record.side_turns.values_mut()) {
                if !matches!(turn.phase, TurnPhase::Running(None)) {
                    continue;
                }
                if running {
                    if self.clients.values().any(|client| client.busy && &client.key == key) {
                        turn.missing_busy_since_ms = None;
                        continue;
                    }
                    let since = turn.missing_busy_since_ms.get_or_insert(now_ms);
                    if now_ms.saturating_sub(*since) < BUSY_GRACE_MS {
                        continue;
                    }
                }
                turn.phase = TurnPhase::Disconnected;
                changed = true;
            }
        }
        changed
    }

    pub fn locator(&self, key: &SessionKey) -> Option<SessionLocator> {
        self.clients
            .values()
            .filter(|binding| &binding.key == key && binding.can_jump())
            .max_by_key(|binding| binding.occurred_at_ms)
            .map(|binding| binding.locator.clone())
            .or_else(|| self.desktop_target(key))
    }

    /// T3 supplies complete snapshots. Drop obsolete rows but preserve viewed receipts.
    pub fn clear_t3_threads(&mut self) {
        self.t3_connected = false;
        self.sessions.retain(|key, _| key.agent != AssistantAgentId::T3Code);
    }

    /// An empty snapshot is a connected source. None means discovery failed.
    pub fn replace_t3_threads(&mut self, events: Option<&[HostEvent]>) {
        self.clear_t3_threads();
        self.t3_connected = events.is_some();
        for event in events.unwrap_or_default() {
            self.apply(event.clone());
        }
    }

    /// A closed connection can only retract its own binding.
    pub fn disconnect_client(&mut self, connection: u64) -> bool {
        self.connection_sources.remove(&connection);
        self.clients.remove(&connection).is_some()
    }

    /// Apply a discovery label only after binding has merged any pending metadata.
    pub fn set_client_fallback_title(&mut self, connection: u64, title: String) -> bool {
        let Some(binding) = self.clients.get(&connection) else {
            return false;
        };
        let Some(record) = self.sessions.get_mut(&binding.key) else {
            return false;
        };
        if !record.title.value.trim().is_empty() || title.trim().is_empty() {
            return false;
        }
        record.title.value = title;
        true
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
        self.reported.retain(|key, _| {
            let Some(record) = sessions.get_mut(key) else {
                return false;
            };
            let running = record
                .latest_turn
                .as_ref()
                .is_some_and(|turn| matches!(turn.phase, TurnPhase::Running(_)));
            let limit = if running {
                REPORT_RUNNING_TTL_MS
            } else {
                REPORT_IDLE_TTL_MS
            };
            if now_ms - record.last_activity_at_ms <= limit {
                return true;
            }
            record.close_report(record.last_activity_at_ms);
            false
        });
        self.reported.len() != before
    }

    /// Desktop hosts can locate a live signal by ID even after a tab switch.
    /// History alone never grants a jump target.
    fn desktop_target(&self, key: &SessionKey) -> Option<SessionLocator> {
        if key.agent == AssistantAgentId::T3Code {
            return self.sessions.contains_key(key).then_some(SessionLocator::Attached);
        }
        if key.agent == AssistantAgentId::Antigravity {
            let record = self.sessions.get(key)?;
            return (self.antigravity_running
                && is_antigravity_session_id(&key.session_id)
                && matches!(
                    self.status(key, record, false),
                    (AssistantStatus::Working, _) | (_, Some(_))
                ))
            .then_some(SessionLocator::Attached);
        }
        let live = self.reported.contains_key(key)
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
        let Some(record) = self.sessions.get(key) else {
            return false;
        };
        let (key, order) =
            if let Some((side, turn)) = record.side_turns.iter().find(|(_, t)| t.order.turn_id == turn_id) {
                (side, turn.order.clone())
            } else if let Some(order) = record.turn_orders.iter().find(|order| order.turn_id == turn_id) {
                (key, order.clone())
            } else {
                return false;
            };
        self.advance_viewed(key.clone(), order, now_ms);
        true
    }

    fn advance_viewed(&mut self, key: SessionKey, order: TurnOrder, viewed_at_ms: i64) -> bool {
        if self.viewed.get(&key).is_some_and(|receipt| receipt.order >= order) {
            return false;
        }
        self.viewed.insert(
            key.clone(),
            ViewedReceipt {
                key,
                order,
                viewed_at_ms,
            },
        );
        true
    }

    /// Clear pending approvals and running turns owned by a disconnected host.
    pub fn expire_source(&mut self, agent: AssistantAgentId, source_id: &str) -> bool {
        // Ingest expires only the last connection after its reconnect grace.
        // A fresh connection starts with a snapshot. Keep resolution tombstones.
        self.source_last_sync_at_ms.remove(&(agent, source_id.to_owned()));
        let mut changed = false;
        for (key, record) in &mut self.sessions {
            if key.agent != agent {
                continue;
            }
            let before = record.pending_approvals.len();
            record.pending_approvals.retain(|(owner, _), _| owner != source_id);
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
            HostEvent::PromptSubmitted { key, turn_order } => {
                if !matches!(key.agent, AssistantAgentId::Claude | AssistantAgentId::Codex) {
                    return false;
                }
                let Some(previous) = self.sessions.get(&key).and_then(|record| record.latest_turn.as_ref()) else {
                    return false;
                };
                previous.acknowledged_by(&turn_order)
                    && self.advance_viewed(key, previous.order.clone(), turn_order.host_started_at_ms)
            }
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
                let id = (source_id, request_id);
                if watermark.is_some_and(|at| occurred_at_ms <= at)
                    || self.tombstones.contains_key(&(key.clone(), id.clone()))
                {
                    return false;
                }
                let record = self.session_mut(&key);
                if !record.remember_event(Some(&id.0), &event_id) {
                    return false;
                }
                record.touch(occurred_at_ms);
                record.pending_approvals.insert(id, occurred_at_ms);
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
                let id = (source_id, request_id);
                self.add_tombstone(key.clone(), id.clone(), occurred_at_ms);
                let Some(record) = self.sessions.get_mut(&key) else {
                    return false;
                };
                if record.pending_approvals.remove(&id).is_none() {
                    return false;
                }
                record.touch(occurred_at_ms);
                true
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
                // A close wins a tie. Keep its timestamp even if the first
                // thing we hear about this session is that it ended.
                if self.reported.get(&key).is_some_and(|at| *at > occurred_at_ms)
                    || self.closed_at_or_after(&key, occurred_at_ms)
                {
                    return false;
                }
                if !open {
                    let record = self.session_or_pending_mut(&key);
                    if record
                        .latest_turn
                        .as_ref()
                        .is_some_and(|turn| turn.occurred_at_ms > occurred_at_ms)
                    {
                        return false;
                    }
                    record.close_report(occurred_at_ms);
                    return self.reported.remove(&key).is_some();
                }
                let record = self.session_mut(&key);
                let changed = record.set_meta(title, None, cwd, (occurred_at_ms, false));
                record.touch(occurred_at_ms);
                self.reported.insert(key, occurred_at_ms) != Some(occurred_at_ms) || changed
            }
            HostEvent::MetadataUpdated {
                key,
                title,
                cwd,
                project,
                occurred_at_ms,
                ..
            } => self
                .session_or_pending_mut(&key)
                .set_meta(title, project, cwd, (occurred_at_ms, true)),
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
        if matches!(phase, TurnPhase::Running(None)) && self.closed_at_or_after(key, occurred_at_ms) {
            return false;
        }
        let record = self.session_mut(key);
        if !record.remember_event(None, event_id) {
            return false;
        }
        let side = side_key(key, &order);
        let previous = match &side {
            Some(id) => record.side_turns.get(id),
            None => record.latest_turn.as_ref(),
        };
        let accept = match previous {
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
            // The Antigravity plugin verifies the first invocation against an
            // explicit user step. A side question only acknowledges its own reply.
            let receipt = previous
                .filter(|turn| {
                    key.agent == AssistantAgentId::Antigravity
                        && matches!(phase, TurnPhase::Running(_))
                        && turn.acknowledged_by(&order)
                })
                .map(|turn| {
                    (
                        side.as_ref().unwrap_or(key).clone(),
                        turn.order.clone(),
                        order.host_started_at_ms,
                    )
                });
            record.touch(occurred_at_ms);
            record.set_meta(title, project, cwd, (occurred_at_ms, false));
            let turn = TurnState {
                order,
                occurred_at_ms,
                phase,
                missing_busy_since_ms: None,
            };
            if let Some(id) = side {
                record.side_turns.insert(id, turn);
            } else {
                record.remember_turn(&turn.order);
                record.latest_turn = Some(turn);
            }
            if let Some((conversation, previous, at)) = receipt {
                self.advance_viewed(conversation, previous, at);
            }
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

        let active_ids: HashSet<_> = active_requests.iter().map(|r| (&r.key, &r.request_id)).collect();
        let mut cleared = Vec::new();
        for (key, record) in &mut self.sessions {
            if key.agent != agent {
                continue;
            }
            // Only this server's requests that predate the snapshot are
            // judged by it; anything newer arrived live and is kept.
            record.pending_approvals.retain(|id, occurred_at_ms| {
                let keep =
                    id.0 != source_id || *occurred_at_ms > snapshot_started_at_ms || active_ids.contains(&(key, &id.1));
                if !keep {
                    cleared.push((key.clone(), id.clone()));
                }
                keep
            });
        }
        // Claude can close a request with an empty snapshot instead of a
        // resolution. A socket timeout alone never confirms a closure.
        for (key, id) in cleared {
            self.add_tombstone(key, id, snapshot_started_at_ms);
        }
        for request in active_requests {
            let id = (source_id.clone(), request.request_id);
            if request.key.agent != agent || self.tombstones.contains_key(&(request.key.clone(), id.clone())) {
                continue;
            }
            let record = self.session_mut(&request.key);
            record.touch(request.occurred_at_ms);
            record.pending_approvals.entry(id).or_insert(request.occurred_at_ms);
        }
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
        let metadata_changed = record.set_meta(title, None, cwd, (occurred_at_ms, false));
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

    fn add_tombstone(&mut self, key: SessionKey, id: ApprovalId, at_ms: i64) {
        self.tombstones
            .entry((key, id))
            .and_modify(|previous| *previous = (*previous).max(at_ms))
            .or_insert(at_ms);
        if self.tombstones.len() > MAX_TOMBSTONES {
            if let Some(oldest) = self
                .tombstones
                .iter()
                .min_by_key(|(_, at)| *at)
                .map(|(key, _)| key.clone())
            {
                self.tombstones.remove(&oldest);
            }
        }
    }

    fn closed_at_or_after(&self, key: &SessionKey, at_ms: i64) -> bool {
        self.sessions
            .get(key)
            .or_else(|| self.pending.get(key))
            .and_then(|record| record.closed_at_ms)
            .is_some_and(|closed| closed >= at_ms)
    }

    fn session_or_pending_mut(&mut self, key: &SessionKey) -> &mut SessionRecord {
        if let Some(record) = self.sessions.get_mut(key) {
            return record;
        }
        if !self.pending.contains_key(key) {
            while self.pending.len() >= MAX_PENDING_SESSIONS {
                let Some(oldest) = self.pending_order.pop_front() else {
                    break;
                };
                self.pending.remove(&oldest);
            }
            self.pending_order.push_back(key.clone());
        }
        self.pending.entry(key.clone()).or_default()
    }

    fn session_mut(&mut self, key: &SessionKey) -> &mut SessionRecord {
        if !self.sessions.contains_key(key) {
            self.create_session(key);
        }
        self.sessions.get_mut(key).expect("session was just ensured")
    }

    fn create_session(&mut self, key: &SessionKey) -> &mut SessionRecord {
        let record = self.pending.remove(key);
        if record.is_some() {
            self.pending_order.retain(|k| k != key);
        }
        self.sessions.entry(key.clone()).or_insert(record.unwrap_or_default())
    }

    fn status<'a>(
        &self,
        key: &'a SessionKey,
        record: &'a SessionRecord,
        busy: bool,
    ) -> (AssistantStatus, Option<&'a TurnState>) {
        if !record.pending_approvals.is_empty() {
            // While waiting on approval, clicking only returns to the host and
            // must not clear any earlier turn's unread receipt.
            return (AssistantStatus::NeedsApproval, None);
        }
        let unread = record
            .latest_turn
            .iter()
            .map(|turn| (key, turn))
            .chain(record.side_turns.iter())
            .filter(|(id, turn)| self.viewed.get(*id).is_none_or(|receipt| receipt.order < turn.order))
            .filter_map(|(_, turn)| {
                let status = match turn.phase {
                    TurnPhase::Finished(TurnOutcome::Replied, _) => AssistantStatus::Replied,
                    TurnPhase::Finished(TurnOutcome::Failed, _) => AssistantStatus::Failed,
                    TurnPhase::Finished(TurnOutcome::Interrupted, _) => AssistantStatus::Interrupted,
                    _ => return None,
                };
                Some((status, turn))
            })
            .max_by_key(|(_, turn)| (turn.occurred_at_ms, &turn.order));
        if let Some((status, turn)) = unread {
            return (status, Some(turn));
        }
        let status = if busy || record.working() {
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
            .chain(self.reported.keys())
            .collect();
        let jumpable: HashSet<&SessionKey> = self
            .clients
            .values()
            .filter(|binding| binding.can_jump())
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
                            AssistantStatus::Working if key.agent == AssistantAgentId::T3Code => false,
                            AssistantStatus::Working if key.agent == AssistantAgentId::Antigravity => {
                                !self.antigravity_running
                            }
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
                            title: record.title.value.clone(),
                            project: project_label(&record.project.value, &record.cwd.value),
                            status,
                            concurrent_work: (unread.is_some()
                                && !record.side_turns.is_empty()
                                && (record.working() || busy.contains(key)))
                            .then_some(true),
                            last_activity_at_ms: unread.map_or(record.last_activity_at_ms, |turn| turn.occurred_at_ms),
                            unread_turn_id: unread.map(|turn| turn.order.turn_id.clone()),
                            reply_preview: unread.and_then(|turn| match &turn.phase {
                                TurnPhase::Finished(_, preview) => preview.clone(),
                                _ => None,
                            }),
                            pending_approvals: record.pending_approvals.len() as u32,
                            can_jump: jumpable.contains(key) || self.desktop_target(key).is_some(),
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
                let active = sessions.partition_point(|s| s.status != AssistantStatus::Recent);
                sessions.truncate(active + MAX_SESSIONS_PER_AGENT);
                AssistantAgent {
                    agent: spec.id,
                    display_name: spec.display_name.to_string(),
                    quota_provider: spec.quota,
                    live: spec.live || (spec.id == AssistantAgentId::T3Code && self.t3_connected),
                    pending_sessions,
                    sessions,
                }
            })
            .collect();
        AssistantSnapshot { revision: 0, agents }
    }
}

fn project_label(project: &str, cwd: &str) -> String {
    let source = if project.is_empty() { cwd } else { project };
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
    fn opencode_ignores_direct_ghostty_but_keeps_its_tmux_pane() {
        let mut store = AssistantStore::new();
        store.apply_from_client(
            1,
            HostEvent::ClientBound {
                event_id: "direct".into(),
                key: key("s1"),
                locator: SessionLocator::GhosttyTerminal {
                    host_pid: 10,
                    client_pid: 20,
                    tty: "/dev/ttys001".into(),
                    window_id: "w1".into(),
                    terminal_id: "t1".into(),
                },
                title: None,
                cwd: None,
                occurred_at_ms: 20,
            },
        );
        assert!(!row(&store, "s1").can_jump);
        assert_eq!(store.locator(&key("s1")), None);

        store.apply_from_client(2, bound_at("s1", "%3", 10));
        assert!(row(&store, "s1").can_jump);
        assert!(matches!(
            store.locator(&key("s1")),
            Some(SessionLocator::TmuxPane { pane_id, .. }) if pane_id == "%3"
        ));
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
    fn submitting_acknowledges_only_a_prior_finished_turn_without_starting_work() {
        let mut store = AssistantStore::new();
        store.apply(codex_reported(true, 900));
        store.apply(codex_turn(1_200, true));
        let submit = |at, id| HostEvent::PromptSubmitted {
            key: codex_key(),
            turn_order: order(at, id),
        };
        assert!(!store.apply(submit(1_100, "queued")));
        assert!(!store.apply(submit(1_500, "t1")));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Replied);
        assert!(store.apply(submit(2_000, "t2")));
        assert!(!store.apply(submit(2_000, "t2")));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Recent);
        let mut restarted = AssistantStore::new();
        restarted.restore_viewed(store.viewed_receipts());
        restarted.apply(codex_turn(1_200, true));
        assert!(codex_row(&restarted).is_none());
        let mut next = codex_turn(2_200, true);
        if let HostEvent::TurnFinished {
            event_id, turn_order, ..
        } = &mut next
        {
            *event_id = "finish2".into();
            *turn_order = order(2_000, "t2");
        }
        restarted.apply(next);
        assert!(!restarted.apply(submit(2_000, "t2")));
        assert!(!restarted.apply(submit(1_501, "late")));
        assert_eq!(codex_row(&restarted).unwrap().unread_turn_id.as_deref(), Some("t2"));
    }

    #[test]
    fn claude_submission_clears_the_matching_reply_only() {
        let mut store = AssistantStore::new();
        for session in ["first", "other"] {
            let mut reply = finished(session, 100, "p1");
            if let HostEvent::TurnFinished { key, .. } = &mut reply {
                key.agent = AssistantAgentId::Claude;
            }
            store.apply(reply);
        }
        let event = crate::assistant::parse_frame(
            r#"{"v":1,"type":"promptSubmitted","key":{"agent":"claude","sessionId":"first"},"turnOrder":{"hostStartedAtMs":200,"turnId":"p2"}}"#,
        ).unwrap();
        assert!(store.apply(event));
        let snapshot = store.snapshot();
        let claude = snapshot
            .agents
            .iter()
            .find(|agent| agent.agent == AssistantAgentId::Claude)
            .unwrap();
        assert_eq!(claude.sessions.len(), 1);
        assert_eq!(claude.sessions[0].session_id, "other");
        assert_eq!(claude.sessions[0].status, AssistantStatus::Replied);
    }

    #[test]
    fn antigravity_followups_acknowledge_main_and_side_independently() {
        let mut store = AssistantStore::new();
        let parent = SessionKey {
            agent: AssistantAgentId::Antigravity,
            ..codex_key()
        };
        let side = "00000000-0000-4000-8000-000000000002";
        let agy = |mut event| {
            match &mut event {
                HostEvent::TurnStarted { key, .. } | HostEvent::TurnFinished { key, .. } => *key = parent.clone(),
                _ => unreachable!(),
            }
            event
        };
        store.apply(agy(finished("s", 100, "step:1")));
        store.apply(agy(finished("s", 110, &format!("btw:{side}:step:1"))));
        store.apply(agy(started("s", 200, "step:3")));
        assert_eq!(store.viewed_receipts().len(), 1);
        assert_eq!(store.viewed_receipts()[0].key, parent);
        let status = |store: &AssistantStore| store.status(&parent, &store.sessions[&parent], false).0;
        assert_eq!(status(&store), AssistantStatus::Replied);
        store.apply(agy(finished("s", 200, "step:3")));
        store.apply(agy(started("s", 300, &format!("btw:{side}:step:4"))));
        let (_, unread) = store.status(&parent, &store.sessions[&parent], false);
        assert_eq!(unread.unwrap().order.turn_id, "step:3");
        assert!(store.viewed_receipts().iter().any(|r| r.key.session_id == side));
    }

    #[test]
    fn hook_reports_follow_host_time_even_when_the_close_arrives_first() {
        let mut store = AssistantStore::new();
        store.apply(codex_reported(false, 200));
        assert!(!store.apply(codex_reported(true, 100)));
        assert!(!store.apply(codex_reported(true, 200)));
        assert!(codex_row(&store).is_none());

        assert!(store.apply(codex_reported(true, 300)));
        assert!(!store.apply(codex_reported(false, 250)));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Recent);
        assert!(store.apply(codex_reported(false, 300)));
        assert!(!store.apply(codex_reported(true, 300)));
        assert!(codex_row(&store).is_none());
    }

    #[test]
    fn reopening_a_hook_session_does_not_resume_its_old_turn_or_lose_a_late_reply() {
        let mut store = AssistantStore::new();
        store.apply(codex_reported(true, 100));
        store.apply(codex_turn(100, false));
        store.apply(codex_reported(false, 200));
        store.apply(codex_reported(true, 300));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Recent);
        store.apply(codex_turn(190, true));
        store.apply(codex_reported(false, 400));
        assert_eq!(codex_row(&store).unwrap().unread_turn_id.as_deref(), Some("t1"));
        store.mark_viewed(&codex_key(), "t1", 500);
        assert!(codex_row(&store).is_none());
    }

    #[test]
    fn a_delayed_start_cannot_revive_a_closed_turn() {
        let mut store = AssistantStore::new();
        store.apply(codex_reported(false, 200));
        store.apply(codex_reported(true, 300));
        store.apply(codex_turn(100, false));
        assert_eq!(codex_row(&store).unwrap().status, AssistantStatus::Recent);
    }

    #[test]
    fn partial_metadata_is_ordered_per_field_before_and_after_opening() {
        let rename = |at, name: &str| HostEvent::MetadataUpdated {
            event_id: format!("rename-{at}"),
            key: codex_key(),
            title: Some(name.into()),
            project: None,
            cwd: None,
            occurred_at_ms: at,
        };
        let mut store = AssistantStore::new();
        store.apply(rename(300, "Pending"));
        store.apply(rename(200, "Old"));
        store.apply(codex_reported(true, 100));
        let row = codex_row(&store).unwrap();
        assert_eq!((row.title.as_str(), row.project.as_str()), ("Pending", "app"));
        store.apply(rename(500, "Renamed"));
        store.apply(codex_reported(true, 100));
        store.apply(codex_reported(true, 400));
        store.apply(rename(450, "Older"));
        let row = codex_row(&store).unwrap();
        assert_eq!(row.title, "Renamed");
        assert_eq!(row.last_activity_at_ms, 400);
        store.apply(codex_reported(true, 500));
        assert_eq!(codex_row(&store).unwrap().title, "Renamed");
        store.apply(codex_reported(true, 600));
        assert_eq!(codex_row(&store).unwrap().title, "Codex thread");
    }

    #[test]
    fn untitled_presence_does_not_block_a_delayed_title_from_replacing_a_fallback() {
        let mut store = AssistantStore::new();
        store.apply_from_client(1, bound_at("s1", "%1", 200));
        assert!(store.set_client_fallback_title(1, "Fallback".into()));
        store.apply_from_client(1, bound_at("s1", "%1", 300));
        store.apply(HostEvent::MetadataUpdated {
            event_id: "rename".into(),
            key: key("s1"),
            title: Some("Named".into()),
            cwd: None,
            project: None,
            occurred_at_ms: 100,
        });
        assert!(!store.set_client_fallback_title(1, "Fallback".into()));
        assert_eq!(row(&store, "s1").title, "Named");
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
    fn only_idle_rows_are_capped() {
        let mut store = AssistantStore::new();
        for i in 0..50 {
            store.apply(finished(&format!("unread-{i}"), i, "t"));
        }
        store.apply(bound("busy", "%1"));
        store.apply(started("busy", 1, "t"));
        assert_eq!(row(&store, "busy").status, AssistantStatus::Working);
        store.apply(finished("extra", 51, "t"));
        for i in 1..=51 {
            store.apply(requested(&format!("pending-{i}"), SRC, "r", i));
            store.apply_from_client(i as u64, bound_at(&format!("idle-{i}"), &format!("%{i}0"), i));
        }
        let snapshot = opencode(&store);
        let count = |status| snapshot.sessions.iter().filter(|s| s.status == status).count();
        assert_eq!(snapshot.pending_sessions, 51);
        assert_eq!(count(AssistantStatus::NeedsApproval), 51);
        assert_eq!(count(AssistantStatus::Replied), 51);
        assert_eq!(count(AssistantStatus::Working), 1);
        assert_eq!(count(AssistantStatus::Recent), 50);
        assert_eq!(snapshot.sessions.last().unwrap().session_id, "idle-2");
    }

    #[test]
    fn resolutions_and_replays_are_scoped_to_the_requesting_session_and_server() {
        let mut store = AssistantStore::new();
        store.apply(requested("s1", SRC, "r", 10));
        assert!(store.apply(requested("s1", "server-b", "r", 10)));
        assert_eq!(row(&store, "s1").pending_approvals, 2);
        assert!(store.apply(resolved("s1", SRC, "r", 20)));
        assert_eq!(row(&store, "s1").pending_approvals, 1);
        assert!(!store.apply(resolved("s1", SRC, "r", 21)));
        assert!(!store.apply(requested("s1", SRC, "r", 11)));
        assert!(store.apply(requested("s2", SRC, "r", 10)));
        assert!(store.apply(requested("s3", "server-b", "r", 10)));
        assert_eq!(opencode(&store).pending_sessions, 3);
    }

    #[test]
    fn a_snapshot_matches_request_ids_within_one_server_and_session() {
        let mut store = AssistantStore::new();
        store.apply(sync(SRC, &[("s1", "r", 10), ("s2", "r", 10)], 20));
        store.apply(sync(SRC, &[("s2", "r", 10)], 30));
        assert_eq!(opencode(&store).pending_sessions, 1);
        store.apply(sync("server-b", &[("s1", "r", 10), ("s2", "r", 10)], 40));
        assert_eq!(row(&store, "s1").pending_approvals, 1);
        assert_eq!(row(&store, "s2").pending_approvals, 2);
        store.expire_source(AssistantAgentId::Opencode, "server-b");
        assert_eq!(row(&store, "s2").pending_approvals, 1);
        assert_eq!(opencode(&store).pending_sessions, 1);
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

        // A later sync must not let an old request through after expiry.
        store.apply(resolved("s1", SRC, "r1", 120));
        store.apply(sync(SRC, &[], 200));
        store.disconnect_client(0);
        store.expire_source(AssistantAgentId::Opencode, SRC);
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
    fn closed_request_replay_protection_is_bounded_across_expired_sources() {
        let mut store = AssistantStore::new();
        let agent = AssistantAgentId::Opencode;
        for i in 0..=MAX_TOMBSTONES {
            let source = format!("source-{i}");
            let request = format!("request-{i}");
            store.apply(sync(&source, &[("s1", &request, i as i64)], i as i64));
            store.apply(resolved("s1", &source, &request, i as i64 + 1));
            store.disconnect_client(0);
            store.expire_source(agent, &source);
        }
        assert!(store.source_last_sync_at_ms.is_empty());
        assert_eq!(store.tombstones.len(), MAX_TOMBSTONES);
        assert!(!store
            .tombstones
            .contains_key(&(key("s1"), ("source-0".into(), "request-0".into()))));
    }

    #[test]
    fn a_reconnecting_source_restores_pending_but_not_snapshot_cleared_requests() {
        let mut store = AssistantStore::new();
        let agent = AssistantAgentId::Opencode;
        let pending = &[("s1", "cleared", 10), ("s1", "waiting", 11)];
        store.apply_from_client(1, sync(SRC, pending, 20));
        store.apply_from_client(1, sync(SRC, &[("s1", "waiting", 11)], 30));
        store.disconnect_client(1);
        assert!(store.expire_source(agent, SRC));
        assert!(opencode(&store).sessions.is_empty());

        store.apply_from_client(2, sync(SRC, &[("s1", "cleared", 10)], 15));
        assert!(opencode(&store).sessions.is_empty());
        store.apply_from_client(2, sync(SRC, &[("s1", "waiting", 11)], 40));
        assert_eq!(row(&store, "s1").pending_approvals, 1);
        assert!(store.sessions[&key("s1")]
            .pending_approvals
            .contains_key(&(SRC.into(), "waiting".into())));
    }

    #[test]
    fn claude_approval_sources_release_their_watermarks_only_after_expiry() {
        let mut store = AssistantStore::new();
        let agent = AssistantAgentId::Claude;
        let key = SessionKey {
            agent,
            session_id: "s1".into(),
        };
        let source = "claude:s1:tool-1";
        let snapshot = |at| HostEvent::SyncPendingApprovals {
            agent,
            source_id: source.into(),
            snapshot_started_at_ms: at,
            active_requests: vec![PendingApprovalSnapshot {
                key: key.clone(),
                request_id: "tool-1".into(),
                summary: String::new(),
                subagent_session_id: None,
                occurred_at_ms: 10,
            }],
        };
        store.apply_from_client(1, snapshot(20));
        store.disconnect_client(1);
        // A reconnect inside the grace period still rejects a stale snapshot.
        assert!(!store.apply_from_client(2, snapshot(15)));
        assert!(store.apply_from_client(2, snapshot(30)));
        assert!(store.apply_from_client(
            2,
            HostEvent::ApprovalResolved {
                event_id: "resolved".into(),
                key: key.clone(),
                source_id: source.into(),
                request_id: "tool-1".into(),
                outcome: ApprovalOutcome::Approved,
                occurred_at_ms: 40,
            }
        ));
        store.disconnect_client(2);
        assert!(!store.expire_source(agent, source), "no visible change");
        assert!(store.source_last_sync_at_ms.is_empty());
        // An already resolved tool must not be resurrected by a replay.
        store.apply_from_client(3, snapshot(30));
        assert!(store.sessions[&key].pending_approvals.is_empty());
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
        for i in 0..=MAX_PENDING_SESSIONS {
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
        // A known-open report must not evict another pending session.
        store.apply(codex_reported(true, 100));
        store.apply_from_client(1, bound("idle-0", "%1"));
        store.apply_from_client(2, bound("idle-1", "%2"));
        assert!(row(&store, "idle-0").title.is_empty());
        assert_eq!(row(&store, "idle-1").title, "idle-1");
    }
}
