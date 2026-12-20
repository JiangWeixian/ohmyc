//! Owns everything the assistant panel runs: its state, the event socket,
//! and the window. Nothing here exists while the setting is off.

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ohmyc_core::assistant::persist::{self, PanelAnchor, PersistedState};
use ohmyc_core::assistant::{
    AssistantAgentId, AssistantSnapshot, AssistantStore, HostEvent, JumpOutcome, SessionKey, SessionLocator,
};
use ohmyc_core::settings::ResolvedSettings;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::codex_jump::{jump_to_codex_thread, CodexHost};
use super::geometry::{default_anchor, frame_for, Frame, WorkArea};
use super::ingest::{self, BindError, EventSink, IngestHandle, CLIENT_GRACE, SOCKET_FILENAME, SOURCE_GRACE};
use super::jump::{jump_to_tmux_pane, Desktop, JumpGate, Runner, TmuxTarget};
use super::{
    antigravity, claude_presence, ghostty, macos, AssistantLayout, AssistantSurface, ASSISTANT_CHANGED_EVENT,
    ASSISTANT_WINDOW_LABEL,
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
            store.snapshot()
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
        snapshot
    }

    fn emit_changed(&self) {
        let _ = self
            .app
            .emit_to(ASSISTANT_WINDOW_LABEL, ASSISTANT_CHANGED_EVENT, self.snapshot());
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
        if self.store.lock().unwrap().apply_from_client(connection, event) {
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
    running.emit_changed();
}

fn start(app: &AppHandle) -> Option<Arc<Running>> {
    let state_path = persist::state_path().ok();
    let persisted = state_path.as_deref().map(persist::load_at).unwrap_or_default();

    let mut store = AssistantStore::new();
    store.restore_viewed(persisted.viewed);

    let work = work_area(app, persisted.anchor);
    let anchor = persisted.anchor.unwrap_or_else(|| default_anchor(work));
    let frame = frame_for(anchor, AssistantSurface::Mini, 0, work);
    let running = Arc::new(Running {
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
    if let Some(program) = claude_presence::binary() {
        let mut presence = claude_presence::ClaudePresence::default();
        watch(
            &running,
            claude_presence::POLL_INTERVAL,
            move || {
                let program = program.clone();
                async move { claude_presence::read_open_sessions(&program).await }
            },
            move |store, sessions, now| presence.update(store, sessions, now),
        );
    }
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
    for task in running.watchers.lock().unwrap().drain(..) {
        task.abort();
    }
    // Taking the handle also breaks the Running <-> sink reference cycle.
    if let Some(ingest) = running.ingest.lock().unwrap().take() {
        ingest.stop();
    }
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

/// The work area of the monitor holding `near`, else the primary monitor's.
fn work_area(app: &AppHandle, near: Option<PanelAnchor>) -> WorkArea {
    let logical = |monitor: &tauri::Monitor| {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        WorkArea {
            x: f64::from(area.position.x) / scale,
            y: f64::from(area.position.y) / scale,
            width: f64::from(area.size.width) / scale,
            height: f64::from(area.size.height) / scale,
        }
    };
    let monitors = app.available_monitors().unwrap_or_default();
    let holding = near.and_then(|anchor| {
        monitors.iter().map(logical).find(|area| {
            anchor.x >= area.x
                && anchor.x < area.x + area.width
                && anchor.y >= area.y
                && anchor.y < area.y + area.height
        })
    });
    holding
        .or_else(|| app.primary_monitor().ok().flatten().as_ref().map(logical))
        .or_else(|| monitors.first().map(logical))
        .unwrap_or(WorkArea {
            x: 0.0,
            y: 0.0,
            width: 1440.0,
            height: 900.0,
        })
}

/// Run `f` with the panel's `NSWindow` on the main thread.
fn with_ns_window(window: &WebviewWindow, f: impl FnOnce(*mut c_void) + Send + 'static) {
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(ns_window) = target.ns_window() {
            f(ns_window);
        }
    });
}

fn open_window(running: &Arc<Running>, frame: Frame) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(
        &running.app,
        ASSISTANT_WINDOW_LABEL,
        WebviewUrl::App("index.html".into()),
    )
    .title("OhMyC Assistant")
    .inner_size(frame.width, frame.height)
    .position(frame.x, frame.y)
    .decorations(false)
    .transparent(true)
    .resizable(false)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .accept_first_mouse(true)
    .focused(false)
    // Shown by `convert_to_panel`; a normal `show()` would take focus.
    .visible(false)
    .build()?;

    // SAFETY: `with_ns_window` passes this window's live NSWindow on the
    // main thread.
    with_ns_window(&window, |ns_window| unsafe { macos::convert_to_panel(ns_window) });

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
    running(app).map_or(AssistantSnapshot { agents: Vec::new() }, |running| running.snapshot())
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
    let work = work_area(app, Some(anchor));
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
    let _ = window.with_webview(move |webview| {
        // A newer request may have replaced this frame before the main thread ran.
        if running.frame() == frame {
            // SAFETY: with_webview supplies this panel and its live WKWebView on the main thread.
            unsafe { macos::set_frame_and_key(&webview, frame) };
        }
    });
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

struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&self, program: &str, args: &[&str]) -> Option<String> {
        let output = std::process::Command::new(program).args(args).output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

struct SystemDesktop;

impl Desktop for SystemDesktop {
    fn activate(&self, pid: i32) -> bool {
        macos::activate_app(pid)
    }
    fn frontmost_pid(&self) -> Option<i32> {
        macos::frontmost_pid()
    }
    fn focus_ghostty_terminal(&self, window_id: &str, terminal_id: &str) -> bool {
        macos::focus_ghostty_terminal(window_id, terminal_id)
    }
    fn wait_ms(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

impl CodexHost for SystemDesktop {
    fn frontmost_bundle_id(&self) -> Option<String> {
        macos::frontmost_bundle_id()
    }
}

fn codex_log_root() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/com.openai.codex"))
}

/// A GUI app's PATH rarely includes Homebrew, so look where tmux lives.
fn tmux_program() -> &'static str {
    ["/opt/homebrew/bin/tmux", "/usr/local/bin/tmux", "/usr/bin/tmux"]
        .into_iter()
        .find(|path| std::path::Path::new(path).exists())
        .unwrap_or("tmux")
}

/// Jump to a session. On a confirmed landing, mark only the turn the user
/// clicked as viewed; every other outcome leaves unread untouched.
pub fn open_session(app: &AppHandle, key: &SessionKey, expected_turn_id: Option<&str>) -> JumpOutcome {
    let Some(running) = running(app) else {
        return JumpOutcome::Unavailable {
            reason: "The assistant panel is off".to_string(),
        };
    };
    let gate_running = running.clone();
    gate_running
        .jump_gate
        .run(|| jump(app, &running, key, expected_turn_id))
        .unwrap_or_else(|| JumpOutcome::Unavailable {
            reason: "Skipped: a newer jump was requested".to_string(),
        })
}

fn jump(app: &AppHandle, running: &Arc<Running>, key: &SessionKey, expected_turn_id: Option<&str>) -> JumpOutcome {
    // A first click may wait for macOS consent. Keep the store available to the watchers.
    let stored = running.store.lock().unwrap().locator(key);
    let on_demand = stored.is_none();
    let locator = match stored {
        Some(locator) => locator,
        None if key.agent == AssistantAgentId::Claude => {
            match claude_presence::direct_pid(&key.session_id)
                .ok_or("No unique active Claude session")
                .and_then(ghostty::binding_on_click)
            {
                Ok(locator) => locator,
                Err(reason) => return JumpOutcome::Unavailable { reason: reason.into() },
            }
        }
        None => {
            return JumpOutcome::Unavailable {
                reason: "No active session attached".into(),
            }
        }
    };
    let outcome = match &locator {
        SessionLocator::TmuxPane {
            socket_path,
            pane_id,
            client_pid,
            client_tty,
            host_pid,
            host_bundle_id,
            host_window_id,
            host_terminal_id,
            ..
        } => {
            if !client_is_alive(*client_pid) {
                return JumpOutcome::Unavailable {
                    reason: "The session's client has closed".to_string(),
                };
            }
            let claude_matches_pane = || {
                key.agent != AssistantAgentId::Claude
                    || claude_presence::matches_pane(
                        &SystemRunner,
                        tmux_program(),
                        socket_path.as_deref(),
                        pane_id,
                        *client_pid,
                        &key.session_id,
                    )
            };
            if !claude_matches_pane() {
                return JumpOutcome::Unconfirmed {
                    reason: "This pane no longer shows the Claude session".to_string(),
                };
            }
            let target = TmuxTarget {
                socket_path: socket_path.as_deref(),
                pane_id,
                client_tty: client_tty.as_deref(),
                host_pid: *host_pid,
                host_bundle_id: host_bundle_id.as_deref(),
                host_window_id: host_window_id.as_deref(),
                host_terminal_id: host_terminal_id.as_deref(),
            };
            let outcome = jump_to_tmux_pane(&target, tmux_program(), &SystemRunner, &SystemDesktop);
            // The store only ever holds a pane's newest client-reported
            // binding; ignore heartbeat timestamp refreshes when verifying
            // that the pane still belongs to this session.
            let still_bound = running
                .store
                .lock()
                .unwrap()
                .locator(key)
                .is_some_and(|current| current.same_tmux_binding(&locator));
            match outcome {
                JumpOutcome::Confirmed if !still_bound || !client_is_alive(*client_pid) || !claude_matches_pane() => {
                    JumpOutcome::Unconfirmed {
                        reason: "The pane is in front, but it no longer shows this session".to_string(),
                    }
                }
                other => other,
            }
        }
        SessionLocator::Attached if key.agent == AssistantAgentId::Antigravity => antigravity::jump(&key.session_id),
        SessionLocator::CodexThread { thread_id } => match codex_log_root() {
            Some(root) => jump_to_codex_thread(thread_id, &root, &SystemRunner, &SystemDesktop),
            None => JumpOutcome::Unavailable {
                reason: "Codex logs could not be located".to_string(),
            },
        },
        SessionLocator::GhosttyTerminal { client_pid, .. } if key.agent == AssistantAgentId::Claude => {
            if on_demand && claude_presence::direct_pid(&key.session_id) != Some(*client_pid) {
                return JumpOutcome::Unconfirmed {
                    reason: "The Claude session changed while waiting for access".into(),
                };
            }
            ghostty::jump(&locator, || {
                let current = running.store.lock().unwrap().locator(key);
                // The silent watcher may not have caught up with a new grant yet.
                (current.as_ref() == Some(&locator) || (on_demand && current.is_none()))
                    && claude_presence::matches_direct_session(*client_pid, &key.session_id)
            })
        }
        _ => JumpOutcome::Unavailable {
            reason: "No active session attached".to_string(),
        },
    };
    match (&outcome, expected_turn_id) {
        (JumpOutcome::Confirmed, Some(turn_id)) => {
            mark_viewed(app, key, turn_id);
        }
        (JumpOutcome::Confirmed, None) => {}
        (JumpOutcome::Unconfirmed { .. }, _) if key.agent == AssistantAgentId::Antigravity => {}
        _ => {
            // Raising another app took the keyboard; the panel stays open,
            // so give it back for arrow keys and `m`.
            if let Some(window) = running.window() {
                let running = running.clone();
                with_ns_window(&window, move |ns_window| {
                    if running.frame().layout.expanded {
                        // SAFETY: the window was converted to the panel when it was opened.
                        unsafe { macos::set_key(ns_window, true) };
                    }
                });
            }
        }
    }
    outcome
}

fn client_is_alive(pid: i32) -> bool {
    pid > 0 && SystemRunner.run("/bin/kill", &["-0", &pid.to_string()]).is_some()
}
