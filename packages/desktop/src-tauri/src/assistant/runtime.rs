//! Owns everything the assistant panel runs: its state, the event socket,
//! and the window. Nothing here exists while the setting is off.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ohmyc_core::assistant::persist::{self, PersistedState};
use ohmyc_core::assistant::{AssistantAgentId, AssistantSnapshot, AssistantStore, HostEvent, JumpOutcome, SessionKey};
use ohmyc_core::settings::ResolvedSettings;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::ingest::{self, BindError, EventSink, IngestHandle, CLIENT_GRACE, SOCKET_FILENAME, SOURCE_GRACE};
use super::jump::{self, JumpGate};
use super::panel::geometry::{default_anchor, frame_for, Frame};
use super::{
    agents::{antigravity, claude, t3code},
    panel, AssistantLayout, AssistantSurface, ASSISTANT_CHANGED_EVENT, ASSISTANT_WINDOW_LABEL,
};

/// Window moves reported this soon after the panel resized itself are its
/// own, not the user dragging.
const OWN_MOVE_WINDOW: Duration = Duration::from_millis(500);

/// Tauri state. `None` while the panel is off.
#[derive(Default)]
pub struct AssistantRuntime(Mutex<Option<Arc<Running>>>);

struct View {
    frame: Frame,
    ignore_moves_until: Instant,
}

struct Running {
    stopped: AtomicBool,
    app: AppHandle,
    store: Mutex<AssistantStore>,
    view: Mutex<View>,
    settings: Mutex<ResolvedSettings>,
    ingest: Mutex<Option<IngestHandle>>,
    watchers: Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>,
    state_path: Option<PathBuf>,
    persist_lock: Mutex<()>,
    jump_gate: JumpGate,
}

impl Running {
    fn snapshot(&self) -> AssistantSnapshot {
        let mut snapshot = {
            let mut store = self.store.lock().unwrap();
            // Hook reports have no disconnect; they age out here, on every
            // read (the panel also refetches on a timer).
            store.expire_reports(chrono::Utc::now().timestamp_millis());
            // Reads and pushes share one sequence across panel restarts. Assign
            // before releasing the store, since delivery can race another capture.
            static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);
            let mut snapshot = store.snapshot();
            snapshot.revision = NEXT_REVISION.fetch_add(1, Ordering::Relaxed);
            snapshot
        };
        let settings = self.settings.lock().unwrap();
        // Show a host with a visible conversation even if quota display is disabled.
        snapshot.agents.retain(|agent| {
            agent.live
                || !agent.sessions.is_empty()
                || agent
                    .quota_provider
                    .is_some_and(|provider| settings.quota_enabled.value && settings.provider_enabled(provider))
        });
        snapshot.agents.sort_by_key(|agent| !agent.live);
        snapshot
    }

    fn emit_changed(&self) {
        let snapshot = self.snapshot();
        if !self.stopped.load(Ordering::Acquire) {
            let _ = self
                .app
                .emit_to(ASSISTANT_WINDOW_LABEL, ASSISTANT_CHANGED_EVENT, snapshot);
        }
    }

    fn persist(&self) {
        let Some(path) = &self.state_path else { return };
        // Serialize snapshot and write together so a delayed window move
        // cannot overwrite a newer viewed receipt with an older snapshot.
        let _guard = self.persist_lock.lock().unwrap();
        let viewed = self.store.lock().unwrap().viewed_receipts();
        let state = PersistedState {
            viewed,
            anchor: Some(self.frame().anchor()),
        };
        if let Err(e) = persist::save_at(path, &state) {
            eprintln!("assistant: could not save state: {e}");
        }
    }

    fn frame(&self) -> Frame {
        self.view.lock().unwrap().frame
    }

    fn window(&self) -> Option<WebviewWindow> {
        self.app.get_webview_window(ASSISTANT_WINDOW_LABEL)
    }
}

impl EventSink for Running {
    fn apply(&self, connection: u64, mut event: HostEvent) {
        // Only the local watcher can attest to a live Desktop client.
        if matches!(&event, HostEvent::ClientBound {key,..} | HostEvent::SessionReported {key,..}
            if key.agent == AssistantAgentId::Antigravity)
        {
            return;
        }
        antigravity::enrich(&mut event);
        let may_acknowledge = matches!(&event, HostEvent::PromptSubmitted { .. })
            || matches!(&event, HostEvent::TurnStarted { key, .. } if key.agent == AssistantAgentId::Antigravity);
        let changed = self.store.lock().unwrap().apply_from_client(connection, event);
        if changed {
            if may_acknowledge {
                self.persist();
            }
            self.emit_changed();
        }
    }

    fn disconnect_client(&self, connection: u64) {
        if self.store.lock().unwrap().disconnect_client(connection) {
            self.emit_changed();
        }
    }

    fn expire_source(&self, agent: AssistantAgentId, source_id: &str) {
        if self.store.lock().unwrap().expire_source(agent, source_id) {
            self.emit_changed();
        }
    }
}

fn running(app: &AppHandle) -> Option<Arc<Running>> {
    app.state::<AssistantRuntime>().0.lock().unwrap().clone()
}

/// Start or stop the whole runtime to match the setting.
pub fn apply_enabled(app: &AppHandle, enabled: bool) {
    let state = app.state::<AssistantRuntime>();
    let mut slot = state.0.lock().unwrap();
    match (enabled, slot.is_some()) {
        (true, false) => *slot = start(app),
        (false, true) => {
            if let Some(running) = slot.take() {
                stop(&running);
            }
        }
        _ => {}
    }
}

/// Update cached quota visibility settings and notify the panel when settings
/// change, avoiding disk reads on every socket event.
pub fn refresh_settings(app: &AppHandle, resolved: &ResolvedSettings) {
    let Some(running) = running(app) else {
        return;
    };
    *running.settings.lock().unwrap() = resolved.clone();
    if let Some(window) = running.window() {
        panel::set_global_keys(&window, resolved);
    }
    running.emit_changed();
}

fn start(app: &AppHandle) -> Option<Arc<Running>> {
    let state_path = persist::state_path().ok();
    let persisted = state_path.as_deref().map(persist::load_at).unwrap_or_default();

    let mut store = AssistantStore::new();
    store.restore_viewed(persisted.viewed);

    let work = panel::work_area(app, persisted.anchor);
    let anchor = persisted.anchor.unwrap_or_else(|| default_anchor(work));
    let frame = frame_for(anchor, AssistantSurface::Mini, 0, work);
    let running = Arc::new(Running {
        stopped: AtomicBool::new(false),
        app: app.clone(),
        store: Mutex::new(store),
        view: Mutex::new(View {
            frame,
            ignore_moves_until: Instant::now() + OWN_MOVE_WINDOW,
        }),
        settings: Mutex::new(ohmyc_core::settings::resolve()),
        ingest: Mutex::new(None),
        watchers: Mutex::new(Vec::new()),
        state_path,
        persist_lock: Mutex::new(()),
        jump_gate: JumpGate::default(),
    });

    if let Err(e) = open_window(&running, frame) {
        eprintln!("assistant: could not open the panel: {e}");
        return None;
    }
    start_ingest(&running);
    if let Some(program) = claude::binary() {
        let mut presence = claude::ClaudePresence::default();
        watch(
            &running,
            claude::POLL_INTERVAL,
            move || {
                let program = program.clone();
                async move { claude::read_open_sessions(&program).await }
            },
            move |store, sessions, now| presence.update(store, sessions, now),
        );
    }
    let mut previous = t3code::Threads::default();
    watch(
        &running,
        Duration::from_secs(5),
        t3code::read,
        move |store, events, _| {
            if previous == events {
                return false;
            }
            store.replace_t3_threads(match &events {
                t3code::Threads::Connected(rows) => Some(rows),
                t3code::Threads::Unavailable => None,
            });
            previous = events;
            true
        },
    );
    let mut presence = antigravity::Presence::default();
    watch(
        &running,
        antigravity::POLL_INTERVAL,
        antigravity::read_open,
        move |store, sessions, now| presence.update(store, sessions, now),
    );
    Some(running)
}

fn stop(running: &Arc<Running>) {
    running.stopped.store(true, Ordering::Release);
    for task in running.watchers.lock().unwrap().drain(..) {
        task.abort();
    }
    // Taking the handle also breaks the Running <-> sink reference cycle.
    if let Some(ingest) = running.ingest.lock().unwrap().take() {
        ingest.stop();
    }
    crate::timeline::clear_activity();
    running.persist();
    if let Some(window) = running.window() {
        let _ = window.destroy();
    }
}

fn start_ingest(running: &Arc<Running>) {
    let Ok(base) = ohmyc_core::store::base_dir() else {
        return;
    };
    let path = base.join(SOCKET_FILENAME);
    match ingest::bind(&path) {
        Ok(listener) => {
            let sink: Arc<dyn EventSink> = running.clone();
            *running.ingest.lock().unwrap() = Some(ingest::spawn(listener, path, sink, SOURCE_GRACE, CLIENT_GRACE));
        }
        Err(BindError::AlreadyRunning) => {
            eprintln!("assistant: another OhMyC instance owns the event socket; live events go to it");
        }
        Err(BindError::Io(e)) => eprintln!("assistant: could not bind the event socket: {e}"),
    }
}

fn watch<T, F>(
    running: &Arc<Running>,
    interval: Duration,
    read: impl Fn() -> F + Send + 'static,
    mut update: impl FnMut(&mut AssistantStore, T, i64) -> bool + Send + 'static,
) where
    T: Default + Send + 'static,
    F: std::future::Future<Output = Option<T>> + Send,
{
    let runtime = Arc::downgrade(running);
    let task = tauri::async_runtime::spawn(async move {
        let mut last_success = Instant::now();
        loop {
            let snapshot = read().await;
            let sessions = match snapshot {
                Some(sessions) => {
                    last_success = Instant::now();
                    Some(sessions)
                }
                None if last_success.elapsed() >= CLIENT_GRACE => Some(Default::default()),
                None => None,
            };
            if let Some(sessions) = sessions {
                let Some(running) = runtime.upgrade() else {
                    break;
                };
                if update(
                    &mut running.store.lock().unwrap(),
                    sessions,
                    chrono::Utc::now().timestamp_millis(),
                ) {
                    running.emit_changed();
                }
            }
            tokio::time::sleep(interval).await;
        }
    });
    running.watchers.lock().unwrap().push(task);
}

fn open_window(running: &Arc<Running>, frame: Frame) -> tauri::Result<()> {
    let window = panel::open_window(&running.app, frame)?;
    panel::set_global_keys(&window, &running.settings.lock().unwrap());
    let on_move = running.clone();
    let moved_window = window.clone();
    window.on_window_event(move |event| {
        let tauri::WindowEvent::Moved(position) = event else {
            return;
        };
        let scale = moved_window.scale_factor().unwrap_or(1.0);
        let changed = {
            let mut view = on_move.view.lock().unwrap();
            if Instant::now() < view.ignore_moves_until {
                return;
            }
            let previous = view.frame;
            view.frame.x = f64::from(position.x) / scale;
            view.frame.y = f64::from(position.y) / scale;
            view.frame != previous
        };
        if changed {
            on_move.persist();
        }
    });
    Ok(())
}

pub fn snapshot(app: &AppHandle) -> AssistantSnapshot {
    app.state::<AssistantRuntime>().0.lock().unwrap().as_ref().map_or_else(
        || AssistantSnapshot {
            revision: 0,
            agents: Vec::new(),
        },
        |running| running.snapshot(),
    )
}

/// Request a resize around Mini and return the requested layout.
pub fn set_layout(app: &AppHandle, surface: AssistantSurface, rows: u32) -> AssistantLayout {
    let Some(running) = running(app) else {
        return AssistantLayout::default();
    };
    let Some(window) = running.window() else {
        return running.frame().layout;
    };
    let anchor = running.frame().anchor();
    let work = panel::work_area(app, Some(anchor));
    let mut frame = frame_for(anchor, surface, rows, work);
    if running.settings.lock().unwrap().assistant_key_display != ohmyc_core::settings::KeyDisplay::Off {
        frame.reserve_keys(work);
    }
    // Only macOS 26+ lets us turn off WebKit's automatic inset above the window.
    if !objc2::available!(macos = 26.0) {
        frame.layout.viewport = None;
    }
    {
        let mut view = running.view.lock().unwrap();
        view.frame = frame;
        view.ignore_moves_until = Instant::now() + OWN_MOVE_WINDOW;
    }
    panel::resize(&window, frame, move || running.frame());
    frame.layout
}

pub fn start_drag(app: &AppHandle) {
    let Some(running) = running(app) else { return };
    if let Some(window) = running.window() {
        // Dragging can start immediately after the hover rail appears.
        running.view.lock().unwrap().ignore_moves_until = Instant::now();
        let _ = window.start_dragging();
    }
}

pub fn mark_viewed(app: &AppHandle, key: &SessionKey, turn_id: &str) -> bool {
    let Some(running) = running(app) else {
        return false;
    };
    let marked = running
        .store
        .lock()
        .unwrap()
        .mark_viewed(key, turn_id, chrono::Utc::now().timestamp_millis());
    if marked {
        running.persist();
        running.emit_changed();
    }
    marked
}

/// Jump to a session. On a confirmed landing, mark only the turn the user
/// clicked as viewed; every other outcome leaves unread untouched.
pub fn open_session(app: &AppHandle, key: &SessionKey, expected_turn_id: Option<&str>) -> JumpOutcome {
    let Some(running) = running(app) else {
        return JumpOutcome::Unavailable {
            reason: "The assistant panel is off".to_string(),
        };
    };
    running
        .jump_gate
        .run(|| {
            let outcome = jump::open(
                key,
                || running.store.lock().unwrap().locator(key),
                || {
                    if let Some(window) = running.window() {
                        let running = running.clone();
                        panel::restore_focus(&window, move || running.frame().layout.expanded);
                    }
                },
            );
            if let (JumpOutcome::Confirmed, Some(turn_id)) = (&outcome, expected_turn_id) {
                mark_viewed(app, key, turn_id);
            }
            outcome
        })
        .unwrap_or_else(|| JumpOutcome::Unavailable {
            reason: "Skipped: a newer jump was requested".to_string(),
        })
}
