//! Receives host events over a Unix socket: one NDJSON `HostEvent` frame per
//! line. Host plugins connect, send a pending-approval snapshot, then stream.
//!
//! There is no spool: while OhMyC is not listening, plugins drop their
//! events and resend a snapshot when they next connect.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ohmyc_core::assistant::{parse_frame, AssistantAgentId, FrameError, HostEvent, SessionLocator};

pub const SOCKET_FILENAME: &str = "assistant-events.sock";
/// How long a disconnected host keeps its pending approvals and running turns.
pub const SOURCE_GRACE: Duration = Duration::from_secs(30);
pub const CLIENT_GRACE: Duration = Duration::from_secs(30);
const MAX_LINE_BYTES: u64 = 1 << 20;
static NEXT_CLIENT_ID: AtomicU64 = AtomicU64::new(1);

pub(super) fn next_client_id() -> u64 {
    NEXT_CLIENT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Where parsed events go.
pub trait EventSink: Send + Sync + 'static {
    fn apply(&self, connection: u64, event: HostEvent);
    fn disconnect_client(&self, connection: u64);
    /// A host server disconnected and did not come back within the grace
    /// period.
    fn expire_source(&self, agent: AssistantAgentId, source_id: &str);
}

#[derive(Debug)]
pub enum BindError {
    /// Another OhMyC instance is listening. Its socket is left alone.
    AlreadyRunning,
    Io(std::io::Error),
}

/// Bind the socket. A leftover file from a crash is replaced; a socket
/// something is still listening on is not.
pub fn bind(path: &Path) -> Result<UnixListener, BindError> {
    if UnixStream::connect(path).is_ok() {
        return Err(BindError::AlreadyRunning);
    }
    let _ = std::fs::remove_file(path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(BindError::Io)?;
    }
    let listener = UnixListener::bind(path).map_err(BindError::Io)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(BindError::Io)?;
    Ok(listener)
}

type SourceKey = (AssistantAgentId, String);

struct Inner {
    sink: Arc<dyn EventSink>,
    stopped: AtomicBool,
    /// Per host server: live connections and the last connection to close it.
    sources: Mutex<HashMap<SourceKey, (usize, u64)>>,
    /// Open connections, so `stop` can close them. Each is removed when it ends.
    streams: Mutex<HashMap<u64, UnixStream>>,
    grace: Duration,
    client_grace: Duration,
}

impl Inner {
    fn register(&self, id: u64, stream: &UnixStream) -> bool {
        let Ok(clone) = stream.try_clone() else { return false };
        // stop() drains under this lock. It either sees this stream or we
        // observe shutdown and leave the accepted stream to be dropped.
        let mut streams = self.streams.lock().unwrap();
        if self.stopped.load(Ordering::SeqCst) {
            return false;
        }
        streams.insert(id, clone);
        true
    }
}

/// Owns the listener. `stop` closes every connection and removes the socket.
pub struct IngestHandle {
    inner: Arc<Inner>,
    path: PathBuf,
}

impl IngestHandle {
    pub fn stop(&self) {
        if self.inner.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        for (_, stream) in self.inner.streams.lock().unwrap().drain() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        // Wake the accept loop so it sees the flag, then remove the file.
        let _ = UnixStream::connect(&self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Drop for IngestHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn spawn(
    listener: UnixListener,
    path: PathBuf,
    sink: Arc<dyn EventSink>,
    grace: Duration,
    client_grace: Duration,
) -> IngestHandle {
    let inner = Arc::new(Inner {
        sink,
        stopped: AtomicBool::new(false),
        sources: Mutex::new(HashMap::new()),
        streams: Mutex::new(HashMap::new()),
        grace,
        client_grace,
    });
    let accept_inner = inner.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            if accept_inner.stopped.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            let id = next_client_id();
            if !accept_inner.register(id, &stream) {
                continue;
            }
            let connection_inner = accept_inner.clone();
            thread::spawn(move || {
                serve(stream, &connection_inner, id);
                connection_inner.streams.lock().unwrap().remove(&id);
            });
        }
    });
    IngestHandle { inner, path }
}

fn event_source(event: &HostEvent) -> Option<SourceKey> {
    match event {
        HostEvent::ApprovalRequested { key, source_id, .. } | HostEvent::ApprovalResolved { key, source_id, .. } => {
            Some((key.agent, source_id.clone()))
        }
        HostEvent::SyncPendingApprovals { agent, source_id, .. } => Some((*agent, source_id.clone())),
        _ => None,
    }
}

fn serve(stream: UnixStream, inner: &Arc<Inner>, connection: u64) {
    let mut reader = BufReader::new(stream);
    let mut seen: Vec<SourceKey> = Vec::new();
    let mut warned_version = false;
    let mut line = String::new();
    let mut client_deadline: Option<Instant> = None;
    loop {
        if let Some(deadline) = client_deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() || reader.get_ref().set_read_timeout(Some(remaining)).is_err() {
                break;
            }
        }
        line.clear();
        let read = (&mut reader).take(MAX_LINE_BYTES).read_line(&mut line);
        match read {
            Ok(0) | Err(_) => break,
            // An unterminated line at the size cap is not a frame; a peer
            // sending one is not speaking this protocol.
            Ok(n) if n as u64 == MAX_LINE_BYTES && !line.ends_with('\n') => break,
            Ok(_) => {}
        }
        if inner.stopped.load(Ordering::SeqCst) {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match parse_frame(trimmed) {
            Ok(event) => {
                if let Some(source) = event_source(&event) {
                    if !seen.contains(&source) {
                        inner.sources.lock().unwrap().entry(source.clone()).or_insert((0, 0)).0 += 1;
                        seen.push(source);
                    }
                }
                if let HostEvent::ClientBound { locator, .. } = &event {
                    if *locator == SessionLocator::None {
                        client_deadline = None;
                        let _ = reader.get_ref().set_read_timeout(None);
                    } else {
                        client_deadline = Some(Instant::now() + inner.client_grace);
                    }
                }
                crate::timeline::observe(&event, trimmed);
                inner.sink.apply(connection, event);
            }
            Err(FrameError::UnsupportedVersion(version)) => {
                if !warned_version {
                    warned_version = true;
                    eprintln!(
                        "assistant: dropping frames with wire version {version:?}; update the OhMyC plugin or app"
                    );
                }
            }
            Err(FrameError::Malformed(reason)) => eprintln!("assistant: dropping malformed frame: {reason}"),
        }
    }
    inner.sink.disconnect_client(connection);
    for source in seen {
        let offline_epoch = {
            let mut sources = inner.sources.lock().unwrap();
            let entry = sources.entry(source.clone()).or_insert((1, 0));
            entry.0 = entry.0.saturating_sub(1);
            (entry.0 == 0).then(|| {
                entry.1 = connection;
                connection
            })
        };
        if let Some(epoch) = offline_epoch {
            schedule_expiry(inner.clone(), source, epoch);
        }
    }
}

fn schedule_expiry(inner: Arc<Inner>, source: SourceKey, epoch: u64) {
    thread::spawn(move || {
        thread::sleep(inner.grace);
        if inner.stopped.load(Ordering::SeqCst) {
            return;
        }
        let mut sources = inner.sources.lock().unwrap();
        // Serialize expiry with registration so an old timer cannot clear a reconnected source.
        if sources.get(&source) != Some(&(0, epoch)) {
            return;
        }
        inner.sink.expire_source(source.0, &source.1);
        sources.remove(&source);
    });
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[derive(Default)]
    struct Recorder {
        events: Mutex<Vec<HostEvent>>,
        expired: Mutex<Vec<String>>,
    }

    impl EventSink for Recorder {
        fn apply(&self, _connection: u64, event: HostEvent) {
            self.events.lock().unwrap().push(event);
        }
        fn disconnect_client(&self, _connection: u64) {}

        fn expire_source(&self, _agent: AssistantAgentId, source_id: &str) {
            self.expired.lock().unwrap().push(source_id.to_string());
        }
    }

    fn wait_until(what: &str, check: impl Fn() -> bool) {
        let start = Instant::now();
        while !check() {
            assert!(start.elapsed() < Duration::from_secs(5), "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn start(dir: &Path, grace: Duration) -> (IngestHandle, Arc<Recorder>, PathBuf) {
        let path = dir.join(SOCKET_FILENAME);
        let recorder = Arc::new(Recorder::default());
        let handle = spawn(
            bind(&path).unwrap(),
            path.clone(),
            recorder.clone(),
            grace,
            CLIENT_GRACE,
        );
        (handle, recorder, path)
    }

    const TURN: &str = r#"{"v":1,"type":"turnStarted","eventId":"e1","key":{"agent":"opencode","sessionId":"ses_1"},"turnOrder":{"hostStartedAtMs":10,"turnId":"t1"},"occurredAtMs":10}"#;
    const ASK: &str = r#"{"v":1,"type":"approvalRequested","eventId":"e2","key":{"agent":"opencode","sessionId":"ses_1"},"sourceId":"srv-1","requestId":"r1","occurredAtMs":11}"#;

    use ohmyc_core::assistant::{AssistantStore, SessionKey};

    impl EventSink for Mutex<AssistantStore> {
        fn apply(&self, connection: u64, event: HostEvent) {
            self.lock().unwrap().apply_from_client(connection, event);
        }

        fn disconnect_client(&self, connection: u64) {
            self.lock().unwrap().disconnect_client(connection);
        }

        fn expire_source(&self, agent: AssistantAgentId, source_id: &str) {
            self.lock().unwrap().expire_source(agent, source_id);
        }
    }

    #[test]
    fn open_sessions_follow_socket_disconnect_and_missed_reports() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SOCKET_FILENAME);
        let store = Arc::new(Mutex::new(AssistantStore::new()));
        let _handle = spawn(
            bind(&path).unwrap(),
            path.clone(),
            store.clone(),
            SOURCE_GRACE,
            Duration::from_millis(400),
        );
        let key = SessionKey {
            agent: AssistantAgentId::Opencode,
            session_id: "ses_a".to_string(),
        };
        let open = r#"{"v":1,"type":"clientBound","eventId":"open","key":{"agent":"opencode","sessionId":"ses_a"},"locator":{"kind":"attached"},"title":"Open conversation","occurredAtMs":100}"#;
        let visible = || {
            store
                .lock()
                .unwrap()
                .snapshot()
                .agents
                .into_iter()
                .find(|agent| agent.agent == key.agent)
                .unwrap()
                .sessions
                .len()
        };
        let mut first = UnixStream::connect(&path).unwrap();
        writeln!(first, "{open}").unwrap();
        wait_until("the open session", || visible() == 1);
        drop(first);
        wait_until("the closed session to disappear", || visible() == 0);

        let mut second = UnixStream::connect(&path).unwrap();
        writeln!(second, "{open}").unwrap();
        wait_until("the reopened session", || visible() == 1);
        let started = Instant::now();
        thread::sleep(Duration::from_millis(180));
        writeln!(second, "{}", open.replace("100", "200")).unwrap();
        while started.elapsed() < Duration::from_millis(460) {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(visible(), 1, "a fresh report keeps the session open");
        wait_until("the silent client to expire", || visible() == 0);
    }

    #[test]
    fn socket_is_private_and_frames_arrive_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let (_handle, recorder, path) = start(dir.path(), SOURCE_GRACE);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        let mut client = UnixStream::connect(&path).unwrap();
        // One frame split across writes, a blank line, then a second frame.
        let (head, tail) = TURN.split_at(40);
        client.write_all(head.as_bytes()).unwrap();
        client.flush().unwrap();
        client.write_all(format!("{tail}\n\n{ASK}\n").as_bytes()).unwrap();
        wait_until("two events", || recorder.events.lock().unwrap().len() == 2);
        let events = recorder.events.lock().unwrap();
        assert!(matches!(events[0], HostEvent::TurnStarted { .. }));
        assert!(matches!(events[1], HostEvent::ApprovalRequested { .. }));
    }

    #[test]
    fn bad_frames_are_dropped_without_ending_the_connection() {
        let dir = tempfile::tempdir().unwrap();
        let (_handle, recorder, path) = start(dir.path(), SOURCE_GRACE);
        let mut client = UnixStream::connect(&path).unwrap();
        let v2 = TURN.replace(r#""v":1"#, r#""v":2"#);
        client
            .write_all(format!("{v2}\nnot json\n{TURN}\n").as_bytes())
            .unwrap();
        wait_until("the valid frame", || recorder.events.lock().unwrap().len() == 1);
    }

    #[test]
    fn a_live_socket_is_not_stolen_but_a_stale_file_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let (handle, _recorder, path) = start(dir.path(), SOURCE_GRACE);
        assert!(matches!(bind(&path), Err(BindError::AlreadyRunning)));
        assert!(path.exists(), "the running instance keeps its socket");

        handle.stop();
        assert!(!path.exists(), "stop removes the socket file");

        // A file nobody listens on, as left behind by a crash.
        drop(UnixListener::bind(&path).unwrap());
        assert!(path.exists());
        assert!(bind(&path).is_ok());
    }

    #[test]
    fn a_disconnected_server_expires_after_the_grace_period() {
        let dir = tempfile::tempdir().unwrap();
        let (_handle, recorder, path) = start(dir.path(), Duration::from_millis(40));
        let mut client = UnixStream::connect(&path).unwrap();
        client.write_all(format!("{ASK}\n").as_bytes()).unwrap();
        wait_until("the request", || recorder.events.lock().unwrap().len() == 1);
        drop(client);
        wait_until("expiry", || recorder.expired.lock().unwrap().as_slice() == ["srv-1"]);
    }

    #[test]
    fn a_background_turn_clears_when_its_socket_source_expires() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SOCKET_FILENAME);
        let store = Arc::new(Mutex::new(AssistantStore::new()));
        let _handle = spawn(
            bind(&path).unwrap(),
            path.clone(),
            store.clone(),
            Duration::from_millis(40),
            CLIENT_GRACE,
        );
        let sync = r#"{"v":1,"type":"syncPendingApprovals","agent":"opencode","sourceId":"srv-1","snapshotStartedAtMs":1,"activeRequests":[]}"#;
        let status = || {
            store
                .lock()
                .unwrap()
                .snapshot()
                .agents
                .into_iter()
                .flat_map(|agent| agent.sessions)
                .find(|session| session.session_id == "ses_1")
                .map(|session| session.status)
        };
        let mut server = UnixStream::connect(&path).unwrap();
        writeln!(server, "{sync}\n{TURN}").unwrap();
        wait_until("a running turn with no client", || {
            matches!(status(), Some(ohmyc_core::assistant::AssistantStatus::Working))
        });
        drop(server);
        wait_until("the disconnected turn to leave the queue", || status().is_none());
    }

    #[test]
    fn a_server_that_reconnects_in_time_keeps_its_requests() {
        let dir = tempfile::tempdir().unwrap();
        let (_handle, recorder, path) = start(dir.path(), Duration::from_millis(150));
        let mut first = UnixStream::connect(&path).unwrap();
        first.write_all(format!("{ASK}\n").as_bytes()).unwrap();
        wait_until("the request", || recorder.events.lock().unwrap().len() == 1);
        drop(first);

        let mut second = UnixStream::connect(&path).unwrap();
        second.write_all(format!("{ASK}\n").as_bytes()).unwrap();
        wait_until("the resent request", || recorder.events.lock().unwrap().len() == 2);
        thread::sleep(Duration::from_millis(300));
        assert!(recorder.expired.lock().unwrap().is_empty());
        drop(second);
    }

    #[test]
    fn ended_connections_release_their_handles() {
        let dir = tempfile::tempdir().unwrap();
        let (handle, recorder, path) = start(dir.path(), SOURCE_GRACE);
        for _ in 0..64 {
            let mut client = UnixStream::connect(&path).unwrap();
            client.write_all(format!("{TURN}\n").as_bytes()).unwrap();
        }
        wait_until("all frames", || recorder.events.lock().unwrap().len() == 64);
        wait_until("handles released", || handle.inner.streams.lock().unwrap().is_empty());
    }

    #[test]
    fn stop_between_accept_and_registration_rejects_the_idle_peer() {
        let dir = tempfile::tempdir().unwrap();
        let (handle, _, _) = start(dir.path(), SOURCE_GRACE);
        let (accepted, mut peer) = UnixStream::pair().unwrap();
        assert!(!handle.inner.stopped.load(Ordering::SeqCst));
        handle.stop();
        assert!(!handle.inner.register(next_client_id(), &accepted));
        peer.set_nonblocking(true).unwrap();
        drop(accepted);
        assert_eq!(peer.read(&mut [0]).unwrap(), 0);
        assert!(handle.inner.streams.lock().unwrap().is_empty());
    }

    #[test]
    fn stop_closes_open_connections() {
        let dir = tempfile::tempdir().unwrap();
        let (handle, recorder, path) = start(dir.path(), Duration::from_millis(10));
        let mut client = UnixStream::connect(&path).unwrap();
        client.write_all(format!("{ASK}\n").as_bytes()).unwrap();
        wait_until("the request", || recorder.events.lock().unwrap().len() == 1);
        handle.stop();
        let mut buf = [0u8; 1];
        assert_eq!(client.read(&mut buf).unwrap_or(0), 0, "peer sees the connection close");
        thread::sleep(Duration::from_millis(60));
        assert!(
            recorder.expired.lock().unwrap().is_empty(),
            "a stopped runtime expires nothing"
        );
    }
}
