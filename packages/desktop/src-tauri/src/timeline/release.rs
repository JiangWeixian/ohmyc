use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use std::collections::BTreeMap;
use std::io::Write;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Release {
    pub(super) version: String,
    pub(super) build_id: String,
    pub(super) digest: String,
    pub(super) market_digest: String,
    pub(super) legacy: Vec<String>,
    pub(super) compatible: String,
    app: String,
    channel: String,
    hosts: Vec<TimelineHost>,
    capabilities: Vec<String>,
    artifact: String,
    #[serde(skip)]
    files: BTreeMap<String, (bool, String)>,
}

fn decode(text: &str) -> Result<String, String> {
    String::from_utf8(STANDARD.decode(text.trim()).map_err(err)?).map_err(err)
}

impl Release {
    pub(super) fn bundled(app: &str) -> Result<Self, String> {
        let config: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).map_err(err)?;
        let key = config["plugins"]["updater"]["pubkey"]
            .as_str()
            .ok_or("Missing signature key.")?;
        Self::verify(
            app,
            key,
            include_bytes!(concat!(env!("OUT_DIR"), "/timeline.json")),
            include_str!(concat!(env!("OUT_DIR"), "/timeline.json.sig")),
            include_bytes!(concat!(env!("OUT_DIR"), "/timeline.files")),
        )
        .map_err(|_| "This app has no verified Timeline build. Your installations stay unchanged.".into())
    }

    fn verify(app: &str, key: &str, manifest: &[u8], signature: &str, artifact: &[u8]) -> Result<Self, String> {
        let key = PublicKey::decode(&decode(key)?).map_err(err)?;
        let sig = Signature::decode(&decode(signature)?).map_err(err)?;
        key.verify(manifest, &sig, true).map_err(err)?;
        let mut release: Release = serde_json::from_slice(manifest).map_err(err)?;
        let channel = if app.contains("-canary.") { "canary" } else { "stable" };
        if release.app != app
            || release.channel != channel
            || hash(artifact) != release.artifact
            || release.hosts != [TimelineHost::Codex, TimelineHost::Opencode, TimelineHost::Antigravity]
            || !["replyPreview", "installationId"]
                .iter()
                .all(|cap| release.capabilities.iter().any(|c| c == cap))
            || release.build_id.is_empty()
            || !release
                .build_id
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-')
            || !semver::VersionReq::parse(&release.compatible)
                .map_err(err)?
                .matches(&semver::Version::parse(&release.version).map_err(err)?)
        {
            return Err("Timeline release mismatch.".into());
        }
        release.files = serde_json::from_slice(artifact).map_err(err)?;
        Ok(release)
    }

    pub(super) fn known(&self, digest: &str) -> bool {
        digest == self.digest || self.legacy.iter().any(|d| d == digest)
    }

    pub(super) fn stage(&self, root: &Path) -> Result<PathBuf, String> {
        let versions = root.join("versions");
        fs::create_dir_all(&versions).map_err(err)?;
        identity(&versions)?;
        let target = versions.join(&self.build_id);
        if !target.try_exists().map_err(err)? {
            let stage = tempfile::tempdir_in(&versions).map_err(err)?;
            for (name, (exec, encoded)) in &self.files {
                if name
                    .split('/')
                    .any(|part| matches!(part, "" | "." | "..") || part.contains(['\\', ':']))
                {
                    return Err("Invalid path in Timeline bundle.".into());
                }
                let path = stage.path().join(name);
                fs::create_dir_all(path.parent().unwrap()).map_err(err)?;
                let mut file = fs::File::create_new(&path).map_err(err)?;
                file.write_all(&STANDARD.decode(encoded).map_err(err)?).map_err(err)?;
                #[cfg(unix)]
                if *exec {
                    use std::os::unix::fs::PermissionsExt;
                    file.set_permissions(fs::Permissions::from_mode(0o755)).map_err(err)?;
                }
                #[cfg(not(unix))]
                let _ = exec;
                file.sync_all().map_err(err)?;
            }
            self.check(stage.path())?;
            fs::rename(stage.path(), &target).map_err(err)?;
        }
        self.check(&target)?;
        Ok(target)
    }

    pub(super) fn check(&self, target: &Path) -> Result<(), String> {
        if tree_digest(target)? != self.market_digest || tree_digest(&target.join("plugins/timeline"))? != self.digest {
            return Err("The staged Timeline build changed.".into());
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn test(target: &Path) -> Self {
        let package = target.join("plugins/timeline");
        let version = read_json(&package.join("package.json")).unwrap()["version"]
            .as_str()
            .unwrap()
            .to_owned();
        let build_id = read_json(&package.join(".ohmyc-build.json")).unwrap_or_default()["buildId"]
            .as_str()
            .unwrap_or("test")
            .to_owned();
        Self {
            version,
            build_id,
            digest: tree_digest(&package).unwrap(),
            market_digest: tree_digest(target).unwrap(),
            legacy: vec![],
            compatible: ">=2.0.0, <3.0.0".into(),
            app: String::new(),
            channel: String::new(),
            hosts: vec![],
            capabilities: vec![],
            artifact: String::new(),
            files: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_and_unsigned_manifests_are_read_only() {
        assert!(Release::verify("1.0.0", "", b"{}", "", b"{}").is_err());
    }

    #[test]
    #[ignore = "run scripts/check-timeline-release.sh with the reviewed plugin package"]
    fn signed_channels_install_only_the_reviewed_bytes() {
        let root = PathBuf::from(std::env::var_os("TIMELINE_REHEARSAL").unwrap());
        let key = fs::read_to_string(root.join("test.key.pub")).unwrap();
        for (name, version) in [("stable", "0.1.0"), ("canary", "0.1.0-canary.1")] {
            let dir = root.join(name);
            let manifest = fs::read(dir.join("timeline.json")).unwrap();
            let signature = fs::read_to_string(dir.join("timeline.json.sig")).unwrap();
            let files = fs::read(dir.join("timeline.files")).unwrap();
            let release = Release::verify(version, &key, &manifest, &signature, &files).unwrap();
            assert!(Release::verify("0.2.0", &key, &manifest, &signature, &files).is_err());
            assert!(Release::verify(version, &key, &manifest, &signature, b"{}").is_err());
            let mut changed: Value = serde_json::from_slice(&manifest).unwrap();
            changed["artifact"] = Value::String(hash(b"{}"));
            assert!(Release::verify(version, &key, &serde_json::to_vec(&changed).unwrap(), &signature, b"{}").is_err());
            let temp = tempfile::tempdir().unwrap();
            let home = temp.path().canonicalize().unwrap();
            let staged = release.stage(&home).unwrap();
            let package = staged.join("plugins/timeline");
            let installed = installation(&package, "test".into(), Value::Null).unwrap();
            assert_eq!(installed.build_id.as_ref(), Some(&release.build_id));
            assert!(!package.join(".claude-plugin").exists());
            if let Some(source) = std::env::var_os("TIMELINE_CODEX_SOURCE") {
                let host = TimelineHost::Codex;
                let mut cx = Context::test(&home, host, &staged);
                cx.release = release.clone();
                codex::seed_release(&cx, Path::new(&source), &staged);
                let old = cx.inspect().unwrap();
                assert_eq!(old.version, release.version);
                let run = |action| manager::apply(&home, cx.root.clone(), host, action, Ok(release.clone())).unwrap();
                let view = run(TimelineAction::Check);
                assert_eq!(view.state, TimelineState::Eligible, "{view:?}");
                let result = run(TimelineAction::Manage {
                    identity: view.identity.unwrap(),
                });
                assert_eq!(result.state, TimelineState::Installed, "{result:?}");
                assert_eq!(cx.inspect().unwrap().digest, release.digest);
                assert_eq!(run(TimelineAction::Stop).state, TimelineState::Manual);
                println!("{name} verified same-version Codex adoption and revocation");
            }
            fs::write(package.join("hooks.json"), "{}").unwrap();
            assert!(release.stage(&home).is_err());
            #[cfg(target_os = "macos")]
            if let Some(old) = std::env::var_os("TIMELINE_LEGACY_DESKTOP") {
                let runtime = home.join(".gemini/config/plugins/ohmyc-timeline");
                fs::create_dir_all(&runtime).unwrap();
                copy_tree(Path::new(&old), &runtime).unwrap();
                let host = TimelineHost::Antigravity;
                let root = home.join(".ohmyc/test-updates/antigravity");
                let run = |action| manager::apply(&home, root.clone(), host, action, Ok(release.clone())).unwrap();
                let view = run(TimelineAction::Check);
                assert_eq!(view.state, TimelineState::Eligible, "{view:?}");
                let view = run(TimelineAction::Manage {
                    identity: view.identity.unwrap(),
                });
                assert_eq!(view.state, TimelineState::Installed, "{view:?}");
                assert_eq!(tree_digest(&runtime).unwrap(), release.digest);
                replay(&home, &runtime);
                assert_eq!(run(TimelineAction::Check).state, TimelineState::Active);
                assert_eq!(run(TimelineAction::Stop).state, TimelineState::Manual);
                println!("{name} verified legacy adoption, active runtime, Chinese final preview and revocation");
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn replay(home: &Path, runtime: &Path) {
        use ohmyc_core::assistant::{parse_frame, HostEvent};
        use serde_json::json;
        use std::{io::Read, os::unix::net::UnixListener, process::Stdio};
        let session = "52e87c55-a3d1-4d18-85f5-01b101021042";
        let transcript = home.join(format!(
            ".gemini/antigravity/brain/{session}/.system_generated/logs/transcript.jsonl"
        ));
        fs::create_dir_all(transcript.parent().unwrap()).unwrap();
        let listener = UnixListener::bind(home.join("assistant-events.sock")).unwrap();
        listener.set_nonblocking(true).unwrap();
        let append = |step: Value| {
            let mut file = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&transcript)
                .unwrap();
            writeln!(file, "{step}").unwrap();
        };
        let hook = |name: &str| {
            let input = json!({"hookEventName":name,"cwd":home,"workspacePaths":[home],"conversationId":session,
                "rootConversationId":session,"transcriptPath":transcript,"lastUserInput":"Check",
                "executionNum":0,"invocationNum":0,"initialNumSteps":1,"fullyIdle":true,"terminationReason":"NO_TOOL_CALL"});
            let mut child = Command::new("node")
                .args(["--no-warnings", "./dist/ingest.mjs", "--hook", "antigravity"])
                .current_dir(runtime)
                .env_clear()
                .env("HOME", home)
                .env("OHMYC_HOME", home)
                .env("PATH", std::env::var_os("PATH").unwrap())
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.to_string().as_bytes())
                .unwrap();
            assert!(child.wait().unwrap().success());
            let mut frame = String::new();
            listener.accept().unwrap().0.read_to_string(&mut frame).unwrap();
            let event = parse_frame(&frame).unwrap();
            manager::observe(&event, &frame);
            event
        };
        let time = chrono::Utc::now().to_rfc3339();
        append(
            json!({"type":"USER_INPUT","source":"USER_EXPLICIT","created_at":time,"step_index":1,"status":"DONE","content":"<USER_REQUEST>\nCheck\n</USER_REQUEST>"}),
        );
        assert!(matches!(hook("PreInvocation"), HostEvent::TurnStarted { .. }));
        append(
            json!({"type":"PLANNER_RESPONSE","source":"MODEL","created_at":time,"step_index":2,"status":"DONE","content":"tool plan","tool_calls":[{}]}),
        );
        append(
            json!({"type":"PLANNER_RESPONSE","source":"MODEL","created_at":time,"step_index":3,"status":"DONE","thinking":"private","content":"更新已完成，验证通过。"}),
        );
        assert!(
            matches!(hook("Stop"),HostEvent::TurnFinished{reply_preview:Some(text),..} if text=="更新已完成，验证通过。")
        );
    }
}
