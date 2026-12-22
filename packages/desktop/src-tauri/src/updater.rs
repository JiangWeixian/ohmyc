use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

pub const UPDATE_CHANGED_EVENT: &str = "update:changed";
const PREFERENCES_FILE: &str = "update-preferences.json";
const STABLE_ENDPOINT: &str = "https://github.com/JiangWeixian/ohmyc/releases/download/updater-stable/latest.json";
const CANARY_ENDPOINT: &str = "https://github.com/JiangWeixian/ohmyc/releases/download/updater-canary/latest.json";

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateChannel {
    Stable,
    Canary,
}

impl UpdateChannel {
    pub fn endpoint(self) -> &'static str {
        match self {
            Self::Stable => STABLE_ENDPOINT,
            Self::Canary => CANARY_ENDPOINT,
        }
    }

    fn endpoint_url(self) -> Result<tauri::Url, UpdateCommandError> {
        tauri::Url::parse(self.endpoint()).map_err(|error| UpdateCommandError::new("Network", error.to_string()))
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckReason {
    Launch,
    Periodic,
    Manual,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    pub version: String,
    pub notes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub published_at: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub downloaded_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub total_bytes: Option<u64>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum UpdateSnapshot {
    Idle {
        channel: UpdateChannel,
        current_version: String,
    },
    Checking {
        channel: UpdateChannel,
        current_version: String,
        reason: CheckReason,
    },
    UpToDate {
        channel: UpdateChannel,
        current_version: String,
        checked_at: String,
    },
    Available {
        channel: UpdateChannel,
        current_version: String,
        release: ReleaseInfo,
    },
    Downloading {
        channel: UpdateChannel,
        current_version: String,
        release: ReleaseInfo,
        progress: DownloadProgress,
    },
    Ready {
        channel: UpdateChannel,
        current_version: String,
        release: ReleaseInfo,
    },
    Installing {
        channel: UpdateChannel,
        current_version: String,
        release: ReleaseInfo,
    },
    Error {
        channel: UpdateChannel,
        current_version: String,
        reason: CheckReason,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        release: Option<ReleaseInfo>,
    },
}

impl UpdateSnapshot {
    pub fn channel(&self) -> UpdateChannel {
        match self {
            Self::Idle { channel, .. }
            | Self::Checking { channel, .. }
            | Self::UpToDate { channel, .. }
            | Self::Available { channel, .. }
            | Self::Downloading { channel, .. }
            | Self::Ready { channel, .. }
            | Self::Installing { channel, .. }
            | Self::Error { channel, .. } => *channel,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEnvelope {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub revision: u64,
    pub snapshot: UpdateSnapshot,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCommandError {
    pub code: String,
    pub message: String,
}

impl UpdateCommandError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    fn busy() -> Self {
        Self::new("Busy", "Another update operation is in progress")
    }

    fn preference(error: impl std::fmt::Display) -> Self {
        Self::new("Preference", error.to_string())
    }

    fn install(error: impl std::fmt::Display) -> Self {
        Self::new("Install", error.to_string())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Operation {
    CheckDownload,
    Install,
}

struct PendingUpdate {
    channel: UpdateChannel,
    release: ReleaseInfo,
    update: Update,
    bytes: Vec<u8>,
}

struct Inner {
    current_version: String,
    envelope: UpdateEnvelope,
    operation: Option<Operation>,
    pending: Option<PendingUpdate>,
}

impl Inner {
    fn new(current_version: String, channel: UpdateChannel) -> Self {
        Self {
            envelope: UpdateEnvelope {
                revision: 0,
                snapshot: UpdateSnapshot::Idle {
                    channel,
                    current_version: current_version.clone(),
                },
            },
            current_version,
            operation: None,
            pending: None,
        }
    }

    fn transition(&mut self, snapshot: UpdateSnapshot) -> UpdateEnvelope {
        self.envelope.revision += 1;
        self.envelope.snapshot = snapshot;
        self.envelope.clone()
    }

    fn transition_with(&mut self, build: impl FnOnce(&str) -> UpdateSnapshot) -> UpdateEnvelope {
        let snapshot = build(&self.current_version);
        self.transition(snapshot)
    }

    fn ensure_idle(&self) -> Result<(), UpdateCommandError> {
        if self.operation.is_some() {
            Err(UpdateCommandError::busy())
        } else {
            Ok(())
        }
    }
}

#[derive(Clone)]
pub struct UpdateManager {
    inner: Arc<Mutex<Inner>>,
    preferences_dir: PathBuf,
}

impl UpdateManager {
    pub fn new(preferences_dir: PathBuf, current_version: String) -> Self {
        let channel = load_channel(&preferences_dir.join(PREFERENCES_FILE), &current_version);
        Self {
            inner: Arc::new(Mutex::new(Inner::new(current_version, channel))),
            preferences_dir,
        }
    }

    pub fn from_app(app: &AppHandle) -> Result<Self, UpdateCommandError> {
        let config_dir = app.path().app_config_dir().map_err(UpdateCommandError::preference)?;
        Ok(Self::new(config_dir, app.package_info().version.to_string()))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get_state(&self) -> UpdateEnvelope {
        self.lock().envelope.clone()
    }

    fn emit(&self, app: &AppHandle, envelope: &UpdateEnvelope) {
        let _ = app.emit(UPDATE_CHANGED_EVENT, envelope);
    }

    fn transition_with(&self, app: &AppHandle, build: impl FnOnce(&str) -> UpdateSnapshot) -> UpdateEnvelope {
        let envelope = self.lock().transition_with(build);
        self.emit(app, &envelope);
        envelope
    }

    pub async fn check(&self, app: AppHandle, reason: CheckReason) -> Result<UpdateEnvelope, UpdateCommandError> {
        let channel = {
            let mut inner = self.lock();
            if inner.operation.is_some() {
                return Ok(inner.envelope.clone());
            }
            let channel = inner.envelope.snapshot.channel();
            inner.operation = Some(Operation::CheckDownload);
            inner.transition_with(|current_version| UpdateSnapshot::Checking {
                channel,
                current_version: current_version.to_owned(),
                reason,
            })
        };
        self.emit(&app, &channel);

        let channel = channel.snapshot.channel();
        let outcome = self.perform_check(&app, channel).await;
        let envelope = {
            let mut inner = self.lock();
            inner.operation = None;
            match outcome {
                Ok(CheckOutcome::UpToDate) => {
                    inner.pending = None;
                    inner.transition_with(|current_version| UpdateSnapshot::UpToDate {
                        channel,
                        current_version: current_version.to_owned(),
                        checked_at: Utc::now().to_rfc3339(),
                    })
                }
                Ok(CheckOutcome::PreserveReady) => {
                    let release = inner
                        .pending
                        .as_ref()
                        .expect("preserved update must remain pending")
                        .release
                        .clone();
                    inner.transition_with(|current_version| UpdateSnapshot::Ready {
                        channel,
                        current_version: current_version.to_owned(),
                        release,
                    })
                }
                Ok(CheckOutcome::Downloaded { update, bytes, release }) => {
                    inner.pending = Some(PendingUpdate {
                        channel,
                        release: release.clone(),
                        update: *update,
                        bytes,
                    });
                    inner.transition_with(|current_version| UpdateSnapshot::Ready {
                        channel,
                        current_version: current_version.to_owned(),
                        release,
                    })
                }
                Err(error) => inner.transition_with(|current_version| UpdateSnapshot::Error {
                    channel,
                    current_version: current_version.to_owned(),
                    reason,
                    message: error.message,
                    release: error.release,
                }),
            }
        };
        self.emit(&app, &envelope);
        Ok(envelope)
    }

    async fn perform_check(&self, app: &AppHandle, channel: UpdateChannel) -> Result<CheckOutcome, CheckError> {
        let updater = app
            .updater_builder()
            .endpoints(vec![channel
                .endpoint_url()
                .map_err(|error| CheckError::without_release(error.message))?])
            .map_err(CheckError::without_release)?
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(CheckError::without_release)?;
        let Some(update) = updater.check().await.map_err(CheckError::without_release)? else {
            return Ok(CheckOutcome::UpToDate);
        };

        let release = ReleaseInfo {
            version: update.version.clone(),
            notes: update.body.clone().unwrap_or_default(),
            published_at: update.date.map(|date| date.to_string()),
        };
        {
            let inner = self.lock();
            if inner
                .pending
                .as_ref()
                .is_some_and(|pending| pending.channel == channel && pending.release.version == release.version)
            {
                return Ok(CheckOutcome::PreserveReady);
            }
        }

        self.transition_with(app, |current_version| UpdateSnapshot::Available {
            channel,
            current_version: current_version.to_owned(),
            release: release.clone(),
        });
        self.transition_with(app, |current_version| UpdateSnapshot::Downloading {
            channel,
            current_version: current_version.to_owned(),
            release: release.clone(),
            progress: DownloadProgress {
                downloaded_bytes: 0,
                total_bytes: None,
            },
        });

        let progress_manager = self.clone();
        let progress_app = app.clone();
        let progress_release = release.clone();
        let bytes = update
            .download(
                move |chunk_length, content_length| {
                    let envelope = {
                        let mut inner = progress_manager.lock();
                        let downloaded_bytes = match &inner.envelope.snapshot {
                            UpdateSnapshot::Downloading { progress, .. } => {
                                progress.downloaded_bytes + chunk_length as u64
                            }
                            _ => chunk_length as u64,
                        };
                        inner.transition_with(|current_version| UpdateSnapshot::Downloading {
                            channel,
                            current_version: current_version.to_owned(),
                            release: progress_release.clone(),
                            progress: DownloadProgress {
                                downloaded_bytes,
                                total_bytes: content_length,
                            },
                        })
                    };
                    progress_manager.emit(&progress_app, &envelope);
                },
                || {},
            )
            .await
            .map_err(|error| CheckError::with_release(error, release.clone()))?;

        Ok(CheckOutcome::Downloaded {
            update: Box::new(update),
            bytes,
            release,
        })
    }

    pub async fn set_channel(
        &self,
        app: AppHandle,
        channel: UpdateChannel,
    ) -> Result<UpdateEnvelope, UpdateCommandError> {
        {
            let mut inner = self.lock();
            inner.ensure_idle()?;
            save_channel(&self.preferences_dir, channel)?;
            if inner.envelope.snapshot.channel() != channel {
                inner.pending = None;
            }
            inner.transition_with(|current_version| UpdateSnapshot::Idle {
                channel,
                current_version: current_version.to_owned(),
            });
        }
        self.emit(&app, &self.get_state());
        self.check(app, CheckReason::Manual).await
    }

    pub async fn install_and_restart(&self, app: AppHandle) -> Result<(), UpdateCommandError> {
        let (update, bytes, release) = {
            let mut inner = self.lock();
            inner.ensure_idle()?;
            if !matches!(inner.envelope.snapshot, UpdateSnapshot::Ready { .. }) {
                return Err(UpdateCommandError::install("No verified update is ready to install"));
            }
            let (update, bytes, release, channel) = {
                let pending = inner.pending.as_ref().expect("ready state must have a pending update");
                (
                    pending.update.clone(),
                    pending.bytes.clone(),
                    pending.release.clone(),
                    pending.channel,
                )
            };
            inner.operation = Some(Operation::Install);
            inner.transition_with(|current_version| UpdateSnapshot::Installing {
                channel,
                current_version: current_version.to_owned(),
                release: release.clone(),
            });
            (update, bytes, release)
        };
        self.emit(&app, &self.get_state());

        if let Err(error) = update.install(&bytes) {
            let envelope = {
                let mut inner = self.lock();
                inner.operation = None;
                let channel = inner.envelope.snapshot.channel();
                inner.transition_with(|current_version| UpdateSnapshot::Error {
                    channel,
                    current_version: current_version.to_owned(),
                    reason: CheckReason::Manual,
                    message: error.to_string(),
                    release: Some(release),
                })
            };
            self.emit(&app, &envelope);
            return Err(UpdateCommandError::install(error));
        }

        #[cfg(not(target_os = "windows"))]
        app.restart();

        #[cfg(target_os = "windows")]
        Ok(())
    }

    pub fn spawn_scheduler(self, app: AppHandle) {
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let _ = self.check(app.clone(), CheckReason::Launch).await;

            let mut interval = tokio::time::interval(Duration::from_secs(4 * 60 * 60));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            interval.tick().await;
            loop {
                interval.tick().await;
                let _ = self.check(app.clone(), CheckReason::Periodic).await;
            }
        });
    }
}

enum CheckOutcome {
    UpToDate,
    PreserveReady,
    Downloaded {
        update: Box<Update>,
        bytes: Vec<u8>,
        release: ReleaseInfo,
    },
}

struct CheckError {
    message: String,
    release: Option<ReleaseInfo>,
}

impl CheckError {
    fn without_release(error: impl std::fmt::Display) -> Self {
        Self {
            message: error.to_string(),
            release: None,
        }
    }

    fn with_release(error: impl std::fmt::Display, release: ReleaseInfo) -> Self {
        Self {
            message: error.to_string(),
            release: Some(release),
        }
    }
}

#[derive(Deserialize, Serialize)]
struct UpdatePreferences {
    version: u32,
    channel: UpdateChannel,
}

fn default_channel(current_version: &str) -> UpdateChannel {
    let prerelease = current_version.split_once('-').map(|(_, suffix)| suffix);
    if prerelease.is_some_and(|suffix| suffix.split(['.', '+']).any(|identifier| identifier == "canary")) {
        UpdateChannel::Canary
    } else {
        UpdateChannel::Stable
    }
}

fn load_channel(path: &Path, current_version: &str) -> UpdateChannel {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<UpdatePreferences>(&raw).ok())
        .filter(|preferences| preferences.version == 1)
        .map(|preferences| preferences.channel)
        .unwrap_or_else(|| default_channel(current_version))
}

fn save_channel(directory: &Path, channel: UpdateChannel) -> Result<(), UpdateCommandError> {
    fs::create_dir_all(directory).map_err(UpdateCommandError::preference)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(UpdateCommandError::preference)?;
    serde_json::to_writer(temporary.as_file_mut(), &UpdatePreferences { version: 1, channel })
        .map_err(UpdateCommandError::preference)?;
    temporary.write_all(b"\n").map_err(UpdateCommandError::preference)?;
    temporary.as_file().sync_all().map_err(UpdateCommandError::preference)?;
    temporary
        .persist(directory.join(PREFERENCES_FILE))
        .map_err(UpdateCommandError::preference)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_preferences_default_from_the_installed_version() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(PREFERENCES_FILE);

        assert_eq!(load_channel(&path, "0.2.0"), UpdateChannel::Stable);
        assert_eq!(load_channel(&path, "0.2.1-canary.42"), UpdateChannel::Canary);
        assert_eq!(load_channel(&path, "0.2.1-canary.42+build.7"), UpdateChannel::Canary);
        assert_eq!(load_channel(&path, "0.2.1-notcanary.1"), UpdateChannel::Stable);
    }

    #[test]
    fn persisted_channels_survive_reconstruction() {
        let directory = tempfile::tempdir().unwrap();
        save_channel(directory.path(), UpdateChannel::Canary).unwrap();
        let manager = UpdateManager::new(directory.path().to_path_buf(), "0.2.0".into());
        assert_eq!(manager.get_state().snapshot.channel(), UpdateChannel::Canary);

        save_channel(directory.path(), UpdateChannel::Stable).unwrap();
        let manager = UpdateManager::new(directory.path().to_path_buf(), "0.2.1-canary.2".into());
        assert_eq!(manager.get_state().snapshot.channel(), UpdateChannel::Stable);
    }

    #[test]
    fn malformed_preferences_use_the_default_without_replacing_the_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(PREFERENCES_FILE);
        fs::write(&path, "{not json").unwrap();

        let manager = UpdateManager::new(directory.path().to_path_buf(), "0.2.1-canary.2".into());
        assert_eq!(manager.get_state().snapshot.channel(), UpdateChannel::Canary);
        assert_eq!(fs::read_to_string(path).unwrap(), "{not json");
    }

    #[test]
    fn unsupported_preference_versions_use_the_default_without_replacing_the_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(PREFERENCES_FILE);
        let raw = r#"{"version":2,"channel":"canary"}"#;
        fs::write(&path, raw).unwrap();

        assert_eq!(load_channel(&path, "0.2.0"), UpdateChannel::Stable);
        assert_eq!(fs::read_to_string(path).unwrap(), raw);
    }

    #[test]
    fn each_channel_has_exactly_one_fixed_https_endpoint() {
        assert_eq!(UpdateChannel::Stable.endpoint(), STABLE_ENDPOINT);
        assert_eq!(UpdateChannel::Canary.endpoint(), CANARY_ENDPOINT);
        assert_ne!(UpdateChannel::Stable.endpoint(), UpdateChannel::Canary.endpoint());
        assert!(UpdateChannel::Stable.endpoint().starts_with("https://"));
        assert!(UpdateChannel::Canary.endpoint().starts_with("https://"));
    }

    #[test]
    fn snapshots_use_the_transport_discriminator_and_camel_case_fields() {
        let envelope = UpdateEnvelope {
            revision: 7,
            snapshot: UpdateSnapshot::Downloading {
                channel: UpdateChannel::Canary,
                current_version: "0.2.0".into(),
                release: ReleaseInfo {
                    version: "0.2.1-canary.8".into(),
                    notes: "## Changes".into(),
                    published_at: None,
                },
                progress: DownloadProgress {
                    downloaded_bytes: 128,
                    total_bytes: None,
                },
            },
        };

        assert_eq!(
            serde_json::to_value(envelope).unwrap(),
            serde_json::json!({
                "revision": 7,
                "snapshot": {
                    "status": "downloading",
                    "channel": "canary",
                    "currentVersion": "0.2.0",
                    "release": {
                        "version": "0.2.1-canary.8",
                        "notes": "## Changes"
                    },
                    "progress": { "downloadedBytes": 128 }
                }
            })
        );
    }

    #[test]
    fn revisions_increase_for_every_snapshot_transition() {
        let mut inner = Inner::new("0.2.0".into(), UpdateChannel::Stable);
        let first = inner.transition(UpdateSnapshot::Checking {
            channel: UpdateChannel::Stable,
            current_version: "0.2.0".into(),
            reason: CheckReason::Launch,
        });
        let second = inner.transition(UpdateSnapshot::UpToDate {
            channel: UpdateChannel::Stable,
            current_version: "0.2.0".into(),
            checked_at: "2026-12-06T00:00:00Z".into(),
        });

        assert_eq!(first.revision, 1);
        assert_eq!(second.revision, 2);
    }

    #[test]
    fn active_operations_reject_conflicting_commands_with_busy() {
        let mut inner = Inner::new("0.2.0".into(), UpdateChannel::Stable);
        inner.operation = Some(Operation::CheckDownload);

        let error = inner.ensure_idle().unwrap_err();
        assert_eq!(error.code, "Busy");
    }
}
