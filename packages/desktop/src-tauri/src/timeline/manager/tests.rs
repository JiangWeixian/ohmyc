use super::*;
use serde_json::json;
use TimelineAction::*;
use TimelineState::*;

#[test]
fn system_data_aliases_allow_offline_stop_but_plugin_links_stay_manual() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let alias = home.join("Application Support");
    let data = home.join("data");
    fs::create_dir(&data).unwrap();
    std::os::unix::fs::symlink(&data, &alias).unwrap();
    let host = TimelineHost::Opencode;
    let root = storage_root(&alias.join("app"), host).unwrap();
    assert_eq!(root, data.join("app/timeline-plugins/opencode"));
    let mut record = Record::default();
    let (_package, cx, _) = opencode::tests::fixture(2);
    record.bind(&cx.inspect().unwrap()).unwrap();
    fs::create_dir_all(&root).unwrap();
    save(&root, &record).unwrap();
    let view = apply(&home, root.clone(), host, Stop, Err("Offline".into())).unwrap();
    assert!(!view.managed && !load(&root).unwrap().managed());
    let linked = root.with_file_name("linked");
    std::os::unix::fs::symlink(&root, &linked).unwrap();
    assert!(apply(&home, linked, host, Stop, Err("Offline".into())).is_err());
}

#[test]
fn a_stalled_host_command_times_out() {
    let mut cmd = Command::new("/bin/sleep");
    cmd.arg("10");
    let result = output_with_timeout(cmd, Duration::from_millis(50));
    assert!(result.unwrap_err().contains("timed out"));
}

fn request(cx: &Context, action: TimelineAction) -> TimelineInstallation {
    apply(&cx.home, cx.root.clone(), cx.host, action, Ok(cx.release.clone())).unwrap()
}

fn adopt(cx: &Context) {
    let view = request(cx, Check);
    assert_eq!(view.state, Eligible, "{view:?}");
    let view = request(
        cx,
        Manage {
            identity: view.identity.unwrap(),
        },
    );
    assert_eq!(view.state, Installed, "{view:?}");
    assert!(view.managed);
    assert_eq!(cx.inspect().unwrap().digest, cx.release.digest);
}

#[test]
fn consent_covers_only_the_reviewed_copy_and_can_be_revoked_offline() {
    let (_tmp, cx, _) = opencode::tests::fixture(2);
    let old = cx.inspect().unwrap();
    assert_eq!(request(&cx, Check).state, Eligible);
    assert!(!cx.root.join("state.json").exists());
    let identity = request(&cx, Check).identity.unwrap();
    assert_eq!(
        request(
            &cx,
            KeepManual {
                identity: identity.clone()
            }
        )
        .state,
        Manual
    );
    assert_eq!(request(&cx, Check).state, Manual);
    let replacement = cx.home.join("other");
    fs::create_dir(&replacement).unwrap();
    copy_tree(&old.runtime, &replacement).unwrap();
    fs::rename(&old.runtime, cx.home.join("previous")).unwrap();
    fs::rename(replacement, &old.runtime).unwrap();
    assert!(apply(
        &cx.home,
        cx.root.clone(),
        cx.host,
        Manage { identity },
        Ok(cx.release.clone())
    )
    .is_err());
    adopt(&cx);
    let installed = cx.inspect().unwrap();
    assert_eq!(request(&cx, Check).state, Installed);
    assert!(
        !apply(&cx.home, cx.root.clone(), cx.host, Stop, Err("Offline".into()))
            .unwrap()
            .managed
    );
    assert_eq!(request(&cx, Check).state, Manual);
    assert_eq!(cx.inspect().unwrap(), installed);
}

#[test]
fn opencode_pin_needs_explicit_consent_again_after_a_manual_repin() {
    for major in [1, 2] {
        let (_tmp, mut cx, _) = opencode::tests::pinned_fixture(major);
        let old = cx.inspect().unwrap();
        let path = Path::new(old.registration["path"].as_str().unwrap());
        let before = fs::read(path).unwrap();
        let offer = request(&cx, Check);
        assert_eq!(offer.state, Eligible);
        assert!(offer.pinned && !offer.managed);
        assert_eq!(offer.current.as_deref(), Some("2.2.3"));
        let identity = offer.identity.unwrap();
        let manual = request(
            &cx,
            KeepManual {
                identity: identity.clone(),
            },
        );
        assert!(manual.pinned && !manual.managed);
        assert_eq!(request(&cx, Check).state, Manual);
        assert_eq!(cx.inspect().unwrap(), old);

        let busy = cx.home.join("running-hosts");
        fs::write(&busy, "opencode").unwrap();
        let action = Manage { identity };
        let waiting = request(&cx, action.clone());
        assert_eq!(waiting.state, Waiting);
        assert!(waiting.pinned && waiting.managed);
        assert_eq!(cx.inspect().unwrap(), old);
        fs::remove_file(busy).unwrap();
        let installed = request(&cx, Check);
        assert_eq!(installed.state, Installed);
        assert!(!installed.pinned && installed.managed);
        assert_eq!(
            installed.path.unwrap(),
            cx.inspect().unwrap().runtime.display().to_string()
        );
        let next = target(&cx.home, cx.host, "2.4.0");
        cx.release = Release::test(&next);
        cx.release.legacy.push(old.digest.clone());
        assert_eq!(request(&cx, Check).state, Installed);
        assert_eq!(cx.inspect().unwrap().version, "2.4.0");

        fs::write(path, &before).unwrap();
        let repinned = request(&cx, Check);
        assert_eq!(repinned.state, Eligible);
        assert!(repinned.pinned && !repinned.managed);
        assert!(apply(&cx.home, cx.root.clone(), cx.host, action, Ok(cx.release.clone())).is_err());
        assert_eq!(fs::read(path).unwrap(), before);
        adopt(&cx);
    }
}

#[test]
fn status_requires_fresh_evidence_from_the_selected_build_and_directory() {
    let (_tmp, cx, _) = opencode::tests::fixture(2);
    adopt(&cx);
    let installed = cx.inspect().unwrap();
    let observe_start = |build: &str, id: &str, at: i64| {
        let line =
            json!({"v":1,"type":"turnStarted","eventId":"start","key":{"agent":"opencode","sessionId":"session"},
            "turnOrder":{"hostStartedAtMs":at,"turnId":"t1"},"occurredAtMs":at,"buildId":build,"installationId":id})
            .to_string();
        observe(&ohmyc_core::assistant::parse_frame(&line).unwrap(), &line);
    };
    let now = Utc::now().timestamp_millis();
    observe_start(&cx.release.build_id, &installed.installation_id, now - 90_000);
    assert_eq!(request(&cx, Check).state, Installed);
    observe_start("other", &installed.installation_id, now);
    assert_eq!(request(&cx, Check).state, Installed);
    observe_start(&cx.release.build_id, &"a".repeat(64), now);
    assert_eq!(request(&cx, Check).state, Installed);
    observe_start(
        &cx.release.build_id,
        &installed.installation_id,
        Utc::now().timestamp_millis(),
    );
    assert_eq!(request(&cx, Check).state, Active);
    #[cfg(target_os = "macos")]
    {
        clear_activity();
        assert_eq!(request(&cx, Check).state, Installed);
    }
    fs::write(installed.runtime.join("custom"), "edit").unwrap();
    assert_eq!(request(&cx, Check).state, Paused);
    assert_eq!(fs::read_to_string(installed.runtime.join("custom")).unwrap(), "edit");
}

fn target(home: &Path, host: TimelineHost, version: &str) -> PathBuf {
    let build = version.replace('.', "-");
    let target = home
        .join(".ohmyc/test-updates")
        .join(host.name())
        .join("versions")
        .join(&build);
    let plugin = target.join("plugins/timeline");
    for path in [
        target.join(".agents/plugins"),
        plugin.join(".codex-plugin"),
        plugin.join(".antigravity-plugin"),
        plugin.join("dist"),
    ] {
        fs::create_dir_all(path).unwrap();
    }
    let write = |path: PathBuf, value: Value| fs::write(path, value.to_string()).unwrap();
    write(
        target.join(".agents/plugins/marketplace.json"),
        json!({"name":"ohmyc","plugins":[{"name":"timeline","source":{"source":"local","path":"./plugins/timeline"},"policy":{"installation":"AVAILABLE","authentication":"ON_INSTALL"},"category":"Productivity"}]}),
    );
    write(
        plugin.join(".codex-plugin/plugin.json"),
        json!({"name":"timeline","version":format!("{version}+codex.1")}),
    );
    write(
        plugin.join(".antigravity-plugin/plugin.json"),
        json!({"name":"ohmyc-timeline","version":version}),
    );
    write(
        plugin.join("package.json"),
        json!({"name":"@ohmyc/timeline-plugin","version":version}),
    );
    write(plugin.join(".ohmyc-build.json"), json!({"buildId":build}));
    write(
        plugin.join("hooks.json"),
        json!({"ohmyc-timeline":{"Stop":[{"command":"true"}]}}),
    );
    fs::write(plugin.join("index.js"), "").unwrap();
    fs::write(plugin.join("dist/index.js"), version).unwrap();
    target
}

fn second_upgrade_and_revoke(mut cx: Context) {
    adopt(&cx);
    let second = target(&cx.home, cx.host, "2.4.0");
    cx.release = Release::test(&second);
    let view = request(&cx, Check);
    assert_eq!(view.state, Installed, "{view:?}");
    let installed = cx.inspect().unwrap();
    assert_eq!(installed.version, "2.4.0");
    let replacement = cx.home.join("reinstall");
    fs::create_dir(&replacement).unwrap();
    copy_tree(&installed.runtime, &replacement).unwrap();
    fs::rename(&installed.runtime, cx.home.join("former-install")).unwrap();
    fs::rename(replacement, &installed.runtime).unwrap();
    let refreshed = request(&cx, Check);
    assert_eq!(refreshed.state, Eligible, "{refreshed:?}");
    assert!(!refreshed.managed);
    adopt(&cx);
    let installed = cx.inspect().unwrap();
    assert!(
        !apply(&cx.home, cx.root.clone(), cx.host, Stop, Err("Offline".into()))
            .unwrap()
            .managed
    );
    cx.release = Release::test(&target(&cx.home, cx.host, "2.5.0"));
    assert_eq!(request(&cx, Check).state, Manual);
    assert_eq!(cx.inspect().unwrap(), installed);
    cx.release.compatible = ">=1.0.0, <2.0.0".into();
    cx.release.version = "1.9.0".into();
    let view = request(&cx, Check);
    assert_eq!(view.state, Unavailable);
    assert!(view.message.contains("newer OhMyC"));
    assert_eq!(cx.inspect().unwrap(), installed);
}

#[test]
fn opencode_updates_twice_then_stops() {
    let (_tmp, cx, _) = opencode::tests::fixture(2);
    second_upgrade_and_revoke(cx);
}

#[test]
#[ignore = "requires Codex CLI and Git"]
fn codex_revocation_at_both_gaps_is_restore_only() {
    for after_add in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().canonicalize().unwrap();
        let host = TimelineHost::Codex;
        let next = target(&home, host, "2.3.0");
        let cx = Context::test(&home, host, &next);
        codex::seed(&cx);
        let old = cx.inspect().unwrap();
        let mut record = Record::default();
        record.bind(&old).unwrap();
        let tx = Transaction {
            data: codex::prepare(&cx, &old, &next).unwrap(),
            old: old.clone(),
            target: next,
        };
        record.pending = Some(tx.clone());
        save(&cx.root, &record).unwrap();
        codex::interrupt(&cx, &tx, after_add);
        let view = request(&cx, Stop);
        assert_eq!(view.state, TimelineState::Restore, "{view:?}");
        assert!(!view.managed);
        assert_eq!(request(&cx, Check).state, TimelineState::Restore);
        let view = request(&cx, TimelineAction::Restore);
        assert_eq!(view.state, Manual, "{view:?}");
        let restored = cx.inspect().unwrap();
        assert_eq!(restored.digest, old.digest);
        assert_eq!(restored.source, old.source);
        assert!(!load(&cx.root).unwrap().managed());
    }
}

#[test]
#[ignore = "requires Codex CLI and Git"]
fn codex_updates_twice_then_stops() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().canonicalize().unwrap();
    let host = TimelineHost::Codex;
    let mut cx = Context::test(&home, host, &target(&home, host, "2.3.0"));
    codex::seed(&cx);
    cx.release.legacy.push(cx.inspect().unwrap().digest);
    second_upgrade_and_revoke(cx);
}

#[cfg(target_os = "macos")]
fn desktop(home: &Path) -> Context {
    let host = TimelineHost::Antigravity;
    let mut cx = Context::test(home, host, &target(home, host, "2.3.0"));
    let runtime = home.join(".gemini/config/plugins/ohmyc-timeline");
    fs::create_dir_all(&runtime).unwrap();
    copy_tree(&target(home, host, "2.0.0").join("plugins/timeline"), &runtime).unwrap();
    cx.release.legacy.push(tree_digest(&runtime).unwrap());
    cx
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires agy CLI"]
fn desktop_exchanges_once_rolls_back_after_a_crash_then_updates_twice() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().canonicalize().unwrap();
    let cx = desktop(&home);
    let old = cx.inspect().unwrap();
    let next = target(&home, cx.host, "2.3.0");
    let tx = Transaction {
        data: antigravity::prepare(&cx, &old, &next).unwrap(),
        old: old.clone(),
        target: next,
    };
    let mut record = Record::default();
    record.bind(&old).unwrap();
    record.pending = Some(tx.clone());
    save(&cx.root, &record).unwrap();
    antigravity::install(&cx, &tx).unwrap();
    assert_eq!(cx.inspect().unwrap().digest, cx.release.digest);
    let ps = home.join("running-hosts");
    record.paused = Some("Interrupted recovery.".into());
    save(&cx.root, &record).unwrap();
    fs::write(&ps, "/Applications/Antigravity.app/Contents/MacOS/Antigravity").unwrap();
    assert_eq!(request(&cx, Retry).state, Waiting);
    assert_eq!(request(&cx, Check).state, Waiting);
    assert_eq!(cx.inspect().unwrap().digest, cx.release.digest);
    fs::remove_file(ps).unwrap();
    let cli = home.join(".local/bin/agy");
    fs::create_dir_all(cli.parent().unwrap()).unwrap();
    let agy = cx.command("agy").unwrap();
    fs::write(
        &cli,
        format!(
            "#!/bin/sh\nif grep -q '2.3.0' '{}/package.json'; then exit 1; fi\nexec '{}' \"$@\"\n",
            old.runtime.display(),
            agy.get_program().to_string_lossy()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(cx.inspect().is_err());
    assert_eq!(request(&cx, Check).state, Paused);
    fs::remove_file(cli).unwrap();
    assert_eq!(cx.inspect().unwrap(), old);
    assert_eq!(request(&cx, Retry).state, Installed);
    assert_eq!(fs::read_dir(old.runtime.parent().unwrap()).unwrap().count(), 1);
    let tmp = tempfile::tempdir().unwrap();
    second_upgrade_and_revoke(desktop(&tmp.path().canonicalize().unwrap()));
}

#[test]
fn stop_while_waiting_cancels_the_queued_install() {
    let (_tmp, cx, _) = opencode::tests::fixture(2);
    let old = cx.inspect().unwrap();
    let busy = cx.home.join("running-hosts");
    fs::write(&busy, "/usr/local/bin/opencode").unwrap();
    let view = request(&cx, Check);
    let action = Manage {
        identity: view.identity.unwrap(),
    };
    assert_eq!(request(&cx, action.clone()).state, Waiting);
    assert_eq!(request(&cx, Stop).state, Manual);
    assert!(apply(&cx.home, cx.root.clone(), cx.host, action, Ok(cx.release.clone())).is_err());
    fs::remove_file(busy).unwrap();
    assert_eq!(request(&cx, Check).state, Manual);
    assert_eq!(cx.inspect().unwrap(), old);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires agy CLI and Codex CLI"]
fn one_failed_upgrade_leaves_other_selected_hosts_and_unselected_files_alone() {
    let (_tmp, opencode, _) = opencode::tests::fixture(2);
    let home = &opencode.home;
    let untouched = home.join(".claude/settings.json");
    fs::create_dir_all(untouched.parent().unwrap()).unwrap();
    fs::write(&untouched, "unchanged").unwrap();
    let other = identity(&untouched).unwrap();
    let agy = desktop(home);
    let mut codex = Context::test(home, TimelineHost::Codex, &target(home, TimelineHost::Codex, "2.3.0"));
    codex::seed(&codex);
    codex.release.legacy.push(codex.inspect().unwrap().digest);
    let prior = opencode.inspect().unwrap();
    let view = request(&opencode, Check);
    fs::write(
        opencode.root.join("versions/next/plugins/timeline/index.js"),
        "modified",
    )
    .unwrap();
    assert_eq!(
        request(
            &opencode,
            Manage {
                identity: view.identity.unwrap()
            }
        )
        .state,
        Paused
    );
    adopt(&agy);
    adopt(&codex);
    assert_eq!(opencode.inspect().unwrap(), prior);
    assert_eq!(identity(&untouched).unwrap(), other);
    assert_eq!(fs::read_to_string(untouched).unwrap(), "unchanged");
}
