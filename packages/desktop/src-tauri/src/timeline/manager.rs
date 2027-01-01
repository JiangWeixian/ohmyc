use super::*;
use chrono::Utc;
use std::{
    collections::HashMap,
    io::Write,
    sync::{LazyLock, Mutex},
    time::Duration,
};

#[derive(Default, Deserialize, Serialize)]
enum Consent {
    #[default]
    Unknown,
    Manual(String),
    Managed {
        identity: String,
        since: i64,
    },
}

#[derive(Default, Deserialize, Serialize)]
struct Record {
    consent: Consent,
    revocations: u64,
    trusted_digest: Option<String>,
    pending: Option<Transaction>,
    paused: Option<String>,
}

impl Record {
    fn bind(&mut self, copy: &Installation) -> Result<(), String> {
        self.consent = Consent::Managed {
            identity: copy.token()?,
            since: Utc::now().timestamp_millis(),
        };
        self.trusted_digest = Some(copy.digest.clone());
        self.pending = None;
        self.paused = None;
        Ok(())
    }

    fn managed(&self) -> bool {
        matches!(self.consent, Consent::Managed { .. })
    }
}

impl Installation {
    fn token(&self) -> Result<String, String> {
        Ok(hash(serde_json::to_vec(self).map_err(err)?))
    }
    fn label(&self) -> String {
        match &self.build_id {
            Some(build) => format!("{} ({})", self.version, build.rsplit('-').next().unwrap_or(build)),
            None => self.version.clone(),
        }
    }
}

struct Activity {
    build: String,
    directory: String,
    time: i64,
}

static ACTIVITY: LazyLock<Mutex<HashMap<TimelineHost, Activity>>> = LazyLock::new(Default::default);

#[cfg(unix)]
pub(crate) fn observe(event: &ohmyc_core::assistant::HostEvent, line: &str) {
    use ohmyc_core::assistant::{AssistantAgentId, HostEvent};
    let HostEvent::TurnStarted {
        key,
        occurred_at_ms,
        turn_order,
        ..
    } = event
    else {
        return;
    };
    let host = match key.agent {
        AssistantAgentId::Antigravity => TimelineHost::Antigravity,
        AssistantAgentId::Opencode => TimelineHost::Opencode,
        AssistantAgentId::Codex => TimelineHost::Codex,
        _ => return,
    };
    let Ok(frame) = serde_json::from_str::<Value>(line) else {
        return;
    };
    let (Some(build), Some(directory)) = (frame["buildId"].as_str(), frame["installationId"].as_str()) else {
        return;
    };
    let now = Utc::now().timestamp_millis();
    if build.len() > 128 || directory.len() != 64 || !(now - 60_000..=now + 1_000).contains(occurred_at_ms) {
        return;
    }
    let time = turn_order.host_started_at_ms.min(*occurred_at_ms).min(now);
    ACTIVITY.lock().unwrap().insert(
        host,
        Activity {
            build: build.into(),
            directory: directory.into(),
            time,
        },
    );
}

#[cfg(target_os = "macos")]
pub(crate) fn clear_activity() {
    ACTIVITY.lock().unwrap().clear();
}

const BUSY: &str = "Close the host to finish updating. OhMyC will try again automatically.";

fn idle(host: TimelineHost) -> Result<(), String> {
    #[cfg(unix)]
    let (program, args) = ("/bin/ps", ["-A", "-o", "comm="]);
    #[cfg(windows)]
    let (program, args) = ("tasklist.exe", ["/FO", "CSV", "/NH"]);
    let mut cmd = Command::new(program);
    cmd.args(args);
    let output = output(cmd)?;
    if !output.status.success() {
        return Err("Could not verify that the host is closed.".into());
    }
    check_processes(host, &String::from_utf8_lossy(&output.stdout))
}

fn check_processes(host: TimelineHost, processes: &str) -> Result<(), String> {
    for line in processes.lines() {
        let name = line
            .trim()
            .split("\",\"")
            .next()
            .unwrap_or_default()
            .trim_matches('"')
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let name = name.trim_end_matches(".exe");
        let running = match host {
            TimelineHost::Codex => name == "codex" || name.starts_with("codex-") || name.starts_with("codex helper"),
            TimelineHost::Opencode => {
                name == "opencode" || name.starts_with("opencode-") || name.starts_with("opencode helper")
            }
            TimelineHost::Antigravity => name == "agy" || name.starts_with("antigravity"),
        };
        if running {
            return Err(BUSY.into());
        }
    }
    Ok(())
}

fn load(root: &Path) -> Result<Record, String> {
    match fs::read(root.join("state.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(err),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Record::default()),
        Err(e) => Err(err(e)),
    }
}

fn save(root: &Path, record: &Record) -> Result<(), String> {
    let mut file = tempfile::NamedTempFile::new_in(root).map_err(err)?;
    file.write_all(&serde_json::to_vec(record).map_err(err)?).map_err(err)?;
    file.as_file().sync_all().map_err(err)?;
    file.persist(root.join("state.json")).map_err(err)?;
    #[cfg(unix)]
    fs::File::open(root).and_then(|dir| dir.sync_all()).map_err(err)?;
    Ok(())
}

impl Context {
    pub(super) fn guard(&self) -> Result<(), String> {
        #[cfg(test)]
        if self.isolated {
            return Ok(());
        }
        let record = load(&self.root)?;
        let authorized = match (&self.authority, &record.consent) {
            (Some(token), Consent::Managed { identity, .. }) => token == identity,
            (Some(token), Consent::Manual(_)) => {
                token == "restore" && self.host == TimelineHost::Codex && record.pending.is_some()
            }
            _ => false,
        };
        if !authorized || self.root.join("stopped").try_exists().map_err(err)? {
            return Err("Timeline management stopped.".into());
        }
        #[cfg(test)]
        if self.root == self.home.join(".ohmyc/test-updates").join(self.host.name()) {
            return check_processes(
                self.host,
                &fs::read_to_string(self.home.join("running-hosts")).unwrap_or_default(),
            );
        }
        idle(self.host)
    }

    fn restore(&self, record: &mut Record, manual: bool) -> Result<Installation, String> {
        let tx = record.pending.as_ref().ok_or("No interrupted update.")?;
        let owner = match &record.consent {
            Consent::Manual(id) | Consent::Managed { identity: id, .. } => id,
            Consent::Unknown => return Err("No consent for this recovery.".into()),
        };
        if *owner != tx.old.token()?
            || record.trusted_digest.as_ref() != Some(&tx.old.digest)
            || tx.target.parent() != Some(self.root.join("versions").as_path())
        {
            return Err("Invalid recovery path.".into());
        }
        self.guard()?;
        let copy = match self.host {
            TimelineHost::Codex => codex::restore(self, tx)?,
            TimelineHost::Opencode => opencode::restore(self, tx)?,
            TimelineHost::Antigravity => {
                antigravity::restore(self, tx)?;
                let installed = self.inspect()?;
                if installed != tx.old {
                    return Err("Antigravity changed during recovery.".into());
                }
                installed
            }
        };
        if copy.digest != tx.old.digest
            || copy.version != tx.old.version
            || (self.host == TimelineHost::Codex && copy.source != tx.old.source)
        {
            return Err("Could not verify the previous installation.".into());
        }
        if manual {
            record.consent = Consent::Manual(copy.token()?);
            record.pending = None;
            record.paused = None;
        } else {
            record.bind(&copy)?;
            record.paused = Some("Restored the previous installation. Retry when ready.".into());
        }
        save(&self.root, record)?;
        Ok(copy)
    }

    fn upgrade(&self, old: &Installation, record: &mut Record) -> Result<Installation, String> {
        self.guard()?;
        let target = self.release.stage(&self.root)?;
        let data = match self.host {
            TimelineHost::Codex => codex::prepare(self, old, &target)?,
            TimelineHost::Opencode => opencode::prepare(self, old, &target)?,
            TimelineHost::Antigravity => antigravity::prepare(self, old, &target)?,
        };
        self.release.check(&target)?;
        if self.inspect()? != *old {
            return Err("Timeline changed during preparation. Review it again.".into());
        }
        self.guard()?;
        record.pending = Some(Transaction {
            old: old.clone(),
            target,
            data,
        });
        save(&self.root, record)?;
        let tx = record.pending.as_ref().unwrap();
        let copy = match self.host {
            TimelineHost::Codex => codex::install(self, tx)?,
            TimelineHost::Opencode => opencode::install(self, tx)?,
            TimelineHost::Antigravity => {
                antigravity::install(self, tx)?;
                let installed = self.inspect()?;
                if tx.data["after"] != serde_json::json!(physical_id(&installed.runtime)?)
                    || installed.directory != identity(&installed.runtime)?
                {
                    return Err("Antigravity changed during installation.".into());
                }
                installed
            }
        };
        if copy.digest != self.release.digest || copy.build_id.as_ref() != Some(&self.release.build_id) {
            return Err("The host did not select the verified Timeline build.".into());
        }
        record.bind(&copy)?;
        save(&self.root, record)?;
        Ok(copy)
    }
}

impl TimelineInstallation {
    fn new(host: TimelineHost) -> Self {
        Self {
            host,
            state: TimelineState::Unavailable,
            managed: false,
            pinned: false,
            identity: None,
            path: None,
            current: None,
            target: None,
            message: String::new(),
        }
    }
    fn describe(&mut self, copy: &Installation) {
        self.path = Some(copy.runtime.display().to_string());
        self.current = Some(copy.label());
        self.pinned = self.host == TimelineHost::Opencode && opencode::is_pinned(copy);
    }

    fn installed(self) -> Self {
        let message = if cfg!(target_os = "macos") {
            "Waiting for a new session with the assistant enabled."
        } else {
            "The host selected the verified build."
        };
        self.status(TimelineState::Installed, message)
    }

    fn status(mut self, state: TimelineState, message: impl Into<String>) -> Self {
        self.state = state;
        self.message = message.into();
        self
    }
    fn failure(self, reason: String) -> Self {
        let state = if reason == BUSY {
            TimelineState::Waiting
        } else if self.managed {
            TimelineState::Paused
        } else {
            TimelineState::Unavailable
        };
        self.status(state, reason)
    }
}

impl Context {
    fn reconcile(&mut self, mut record: Record, action: TimelineAction) -> Result<TimelineInstallation, String> {
        use TimelineState::*;
        let mut view = TimelineInstallation::new(self.host);
        view.target = Some(format!(
            "{} ({})",
            self.release.version,
            self.release.build_id.rsplit('-').next().unwrap_or_default()
        ));
        view.managed = record.managed();
        if let Consent::Managed { identity, .. } = &record.consent {
            self.authority = Some(identity.clone());
        }
        if let Some(tx) = &record.pending {
            view.describe(&tx.old);
            if !record.managed() {
                if self.host == TimelineHost::Codex && codex::needs_restore(self, tx) {
                    if !matches!(action, TimelineAction::Restore) {
                        return Ok(view.status(
                            Restore,
                            "Codex cannot load Timeline. Restore the previous marketplace and plugin to use it again.",
                        ));
                    }
                    self.authority = Some("restore".into());
                    if let Err(e) = self.restore(&mut record, true) {
                        return Ok(view.status(Restore, e));
                    }
                    return Ok(view.status(Manual, "Restored the previous installation. Automatic updates are off."));
                }
                record.pending = None;
                save(&self.root, &record)?;
            } else {
                if let Some(reason) = &record.paused {
                    if !matches!(action, TimelineAction::Retry) {
                        return Ok(view.failure(reason.clone()));
                    }
                    record.paused = None;
                    save(&self.root, &record)?;
                }
                match self.restore(&mut record, false) {
                    Ok(restored) => view.describe(&restored),
                    Err(e) => {
                        if e != BUSY {
                            record.paused = Some(e.clone());
                            save(&self.root, &record)?;
                        }
                        return Ok(view.failure(e));
                    }
                }
                return Ok(view.status(Paused, "Restored the previous installation. Retry when ready."));
            }
        }
        let copy = match self.inspect() {
            Ok(copy) => copy,
            Err(e) if !view.managed && self.host == TimelineHost::Opencode && opencode::configured(self) => {
                return Ok(view.status(Configured, e));
            }
            Err(e) => return Ok(view.failure(e)),
        };
        view.describe(&copy);
        let token = copy.token()?;
        let same = matches!(&record.consent, Consent::Managed {identity, ..} if identity == &token);
        let current = semver::Version::parse(&copy.version).map_err(err)?;
        let target = semver::Version::parse(&self.release.version).map_err(err)?;
        let newer = current.cmp_precedence(&target).is_gt();
        if newer
            && !semver::VersionReq::parse(&self.release.compatible)
                .map_err(err)?
                .matches(&current)
        {
            return Ok(view.status(
                Unavailable,
                "This version needs a newer OhMyC release. Automatic downgrades are off.",
            ));
        }
        if !self.release.known(&copy.digest) && record.trusted_digest.as_ref() != Some(&copy.digest) {
            return Ok(view.failure("Unrecognized or modified files. OhMyC left this installation unchanged.".into()));
        }
        if !same {
            if record.managed() {
                record.consent = Consent::Unknown;
                record.paused = None;
                save(&self.root, &record)?;
                view.managed = false;
            }
            let selection = hash(format!(
                "{}:{}:{}:{}",
                self.host.name(),
                record.revocations,
                token,
                self.release.digest
            ));
            view.identity = Some(selection.clone());
            match action {
                TimelineAction::Manage { ref identity } if identity == &selection => {
                    record.bind(&copy)?;
                    save(&self.root, &record)?;
                    self.authority = Some(token);
                    view.managed = true;
                    view.identity = None;
                }
                TimelineAction::KeepManual { identity } if identity == selection => {
                    record.trusted_digest = Some(copy.digest.clone());
                    record.consent = Consent::Manual(token);
                    save(&self.root, &record)?;
                    return Ok(view.status(Manual, "Automatic updates are off."));
                }
                TimelineAction::Manage { .. } | TimelineAction::KeepManual { .. } => {
                    return Err("This installation changed. Check again before selecting it.".into())
                }
                _ if matches!(&record.consent,Consent::Manual(t) if *t==token) => {
                    return Ok(view.status(Manual, "Automatic updates are off."))
                }
                _ => return Ok(view.status(Eligible, copy.source)),
            }
        }
        if newer || copy.digest == self.release.digest {
            let active = ACTIVITY.lock().unwrap().get(&self.host).is_some_and(|e| {
                e.directory == copy.installation_id
                    && Some(&e.build) == copy.build_id.as_ref()
                    && matches!(record.consent,Consent::Managed{since,..} if e.time>since)
            });
            return Ok(if active {
                view.status(Active, "Confirmed by a new session.")
            } else if newer {
                view.status(Installed, "A newer compatible version is already installed.")
            } else {
                view.installed()
            });
        }
        if let Some(message) = &record.paused {
            if !matches!(action, TimelineAction::Retry) {
                return Ok(view.status(Paused, message));
            }
            record.paused = None;
            save(&self.root, &record)?;
        }
        match self.upgrade(&copy, &mut record) {
            Ok(installed) => {
                view.describe(&installed);
                Ok(view.installed())
            }
            Err(e) if e == BUSY => Ok(view.failure(e)),
            Err(e) => {
                if record.pending.is_some() {
                    match self.restore(&mut record, false) {
                        Ok(restored) => view.describe(&restored),
                        Err(reason) => {
                            if reason != BUSY {
                                record.paused = Some(reason.clone());
                                save(&self.root, &record)?;
                            }
                            return Ok(view.failure(reason));
                        }
                    }
                    return Ok(view.status(Paused, format!("{e} Restored the previous installation.")));
                }
                record.paused = Some(e.clone());
                save(&self.root, &record)?;
                Ok(view.failure(e))
            }
        }
    }
}

pub(super) fn apply(
    home: &Path,
    root: PathBuf,
    host: TimelineHost,
    action: TimelineAction,
    release: Result<Release, String>,
) -> Result<TimelineInstallation, String> {
    let mut view = TimelineInstallation::new(host);
    let stop = matches!(action, TimelineAction::Stop);
    if !root.exists() && !stop {
        if let Err(e) = &release {
            return Ok(view.failure(e.clone()));
        }
    }
    fs::create_dir_all(&root).map_err(err)?;
    identity(&root)?;
    let stopped = root.join("stopped");
    if stop {
        let marker = tempfile::NamedTempFile::new_in(&root).map_err(err)?;
        marker.as_file().sync_all().map_err(err)?;
        marker.persist(&stopped).map_err(err)?;
    }
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("lock"))
        .map_err(err)?;
    lock.lock().map_err(err)?;
    let mut record = load(&root)?;
    if stopped.try_exists().map_err(err)? {
        record.revocations = record.revocations.saturating_add(1);
        let id = match &record.consent {
            Consent::Managed { identity, .. } | Consent::Manual(identity) => Some(identity.clone()),
            Consent::Unknown => None,
        };
        record.consent = id.map_or(Consent::Unknown, Consent::Manual);
        record.paused = None;
        save(&root, &record)?;
        fs::remove_file(&stopped).map_err(err)?;
    }
    view.managed = record.managed();
    let release = match release {
        Ok(release) => release,
        Err(e) => return Ok(view.status(TimelineState::Unavailable, e)),
    };
    let mut cx = Context {
        home: home.to_owned(),
        root,
        host,
        release,
        authority: None,
        #[cfg(test)]
        isolated: false,
    };
    cx.reconcile(record, action)
}

// Resolve the OS data directory before checking the app-owned tree. The
// system path can itself be an alias, but managed subdirectories cannot.
fn storage_root(app_data: &Path, host: TimelineHost) -> Result<PathBuf, String> {
    let parent = app_data.parent().ok_or("Missing app data directory.")?;
    let base = match dunce::canonicalize(parent) {
        Ok(path) => path,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => parent.to_owned(),
        Err(e) => return Err(err(e)),
    };
    Ok(base
        .join(app_data.file_name().ok_or("Missing app directory name.")?)
        .join("timeline-plugins")
        .join(host.name()))
}

fn run(app: &tauri::AppHandle, host: TimelineHost, action: TimelineAction) -> Result<TimelineInstallation, String> {
    use tauri::Manager;
    let home = dunce::canonicalize(dirs::home_dir().ok_or("Missing home directory.")?).map_err(err)?;
    let root = storage_root(&app.path().app_local_data_dir().map_err(err)?, host)?;
    let release = Release::bundled(&app.package_info().version.to_string()).and_then(|release| {
        let redirected = match host {
            TimelineHost::Codex => std::env::var_os("CODEX_HOME").is_some_and(|dir| dir != home.join(".codex")),
            TimelineHost::Opencode => {
                ["OPENCODE_CONFIG", "OPENCODE_CONFIG_DIR", "OPENCODE_CONFIG_CONTENT"]
                    .iter()
                    .any(|key| std::env::var_os(key).is_some())
                    || [("XDG_CONFIG_HOME", ".config"), ("XDG_CACHE_HOME", ".cache")]
                        .iter()
                        .any(|(key, path)| std::env::var_os(key).is_some_and(|dir| dir != home.join(path)))
            }
            TimelineHost::Antigravity => false,
        };
        if redirected {
            Err("Custom configuration paths stay manual.".into())
        } else {
            Ok(release)
        }
    });
    apply(&home, root, host, action, release)
}

#[tauri::command]
pub async fn update_timeline(
    window: tauri::WebviewWindow,
    host: TimelineHost,
    action: TimelineAction,
) -> Result<TimelineInstallation, String> {
    use tauri::Manager;
    if window.label() != crate::windows::MAIN_LABEL {
        return Err("Open Updates in the main window.".into());
    }
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || check_or_queue(app, host, action))
        .await
        .map_err(err)?
}

fn check_or_queue(
    app: tauri::AppHandle,
    host: TimelineHost,
    action: TimelineAction,
) -> Result<TimelineInstallation, String> {
    static QUEUED: LazyLock<Mutex<std::collections::HashSet<TimelineHost>>> = LazyLock::new(Default::default);
    let view = run(&app, host, action)?;
    if view.state == TimelineState::Waiting && QUEUED.lock().unwrap().insert(host) {
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(30)).await;
            QUEUED.lock().unwrap().remove(&host);
            tauri::async_runtime::spawn_blocking(move || check_or_queue(app, host, TimelineAction::Check));
        });
    }
    Ok(view)
}

pub fn schedule(app: tauri::AppHandle) {
    for host in [TimelineHost::Codex, TimelineHost::Opencode, TimelineHost::Antigravity] {
        let handle = app.clone();
        tauri::async_runtime::spawn_blocking(move || check_or_queue(handle, host, TimelineAction::Check));
    }
}

#[cfg(all(test, unix))]
mod tests;
