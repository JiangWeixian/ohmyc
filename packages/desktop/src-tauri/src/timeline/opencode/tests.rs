use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};

const CONFIG: &str = ".config/opencode/opencode.jsonc";

fn package(dir: &Path, version: &str, build: Option<&str>) {
    fs::create_dir_all(dir.join("dist")).unwrap();
    fs::write(
        dir.join("package.json"),
        json!({"name":NPM,"version":version}).to_string(),
    )
    .unwrap();
    fs::write(dir.join("index.js"), "export * from './dist/index.js'").unwrap();
    fs::write(dir.join("dist/index.js"), version).unwrap();
    if let Some(id) = build {
        fs::write(dir.join(".ohmyc-build.json"), json!({"buildId":id}).to_string()).unwrap();
    }
}

pub(in crate::timeline) fn fixture(major: u64) -> (tempfile::TempDir, Context, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let exe = home.join(".opencode/bin/opencode");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    let version = if major == 1 { "1.18.29" } else { "opencode v2.6.3" };
    fs::write(&exe, format!("#!/bin/sh\necho '{version}'\n")).unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();

    let path = home.join(CONFIG);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let field = if major == 1 { "plugin" } else { "plugins" };
    let text = format!(
        r#"{{
        // 保留 @ohmyc/timeline-plugin
        "{field}": ["before", "{NPM}", /* after */ "after",],
        "model": "local/example",
    }}"#
    );
    fs::write(path, text).unwrap();

    let cache = home.join(".cache/opencode");
    let resolution = if major == 1 {
        cache.join("packages").join(LATEST)
    } else {
        cache.join("npm").join(LATEST).join("1234")
    };
    let runtime = resolution.join(MODULE);
    package(&runtime, "2.2.3", None);
    let root = json!({"dependencies":{"@ohmyc/timeline-plugin":"2.2.3"}});
    let record = json!({
        "version":"2.2.3",
        "resolved":"https://registry.npmjs.org/@ohmyc/timeline-plugin/-/timeline-plugin-2.2.3.tgz",
        "integrity":"sha512-test"
    });
    fs::write(resolution.join("package.json"), root.to_string()).unwrap();
    fs::write(
        resolution.join("package-lock.json"),
        json!({"packages":{"":root,(MODULE):record}}).to_string(),
    )
    .unwrap();

    let target = home.join(".ohmyc/test-updates/opencode/versions/next");
    package(&target.join("plugins/timeline"), "2.2.4", Some("next"));
    let mut cx = Context::test(&home, TimelineHost::Opencode, &target);
    cx.release.legacy.push(tree_digest(&runtime).unwrap());
    (dir, cx, target)
}

fn begin(cx: &Context, target: &Path) -> Transaction {
    let old = inspect(cx).unwrap();
    let data = prepare(cx, &old, target).unwrap();
    Transaction {
        old,
        target: target.to_path_buf(),
        data,
    }
}

pub(in crate::timeline) fn pinned_fixture(major: u64) -> (tempfile::TempDir, Context, PathBuf) {
    let (dir, cx, target) = fixture(major);
    let cfg = config(&cx).unwrap();
    let cache = cx
        .home
        .join(".cache/opencode")
        .join(if major == 1 { "packages" } else { "npm" });
    fs::rename(cache.join(LATEST), cache.join(format!("{NPM}@2.2.3"))).unwrap();
    // A slash can be escaped in JSON. Rollback must retain the original spelling.
    fs::write(&cfg.path, cfg.with_literal(r#""@ohmyc\/timeline-plugin@2.2.3""#)).unwrap();
    (dir, cx, target)
}

#[test]
fn pinned_rollback_preserves_the_literal_or_uses_an_offline_copy_if_the_cache_changed() {
    for major in [1, 2] {
        let (_temp, cx, target) = pinned_fixture(major);
        let path = cx.home.join(CONFIG);
        let original = fs::read_to_string(&path).unwrap();
        let tx = begin(&cx, &target);
        assert!(is_pinned(&tx.old));
        install(&cx, &tx).unwrap();
        assert!(!is_pinned(&inspect(&cx).unwrap()));
        restore(&cx, &tx).unwrap();
        restore(&cx, &tx).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert_eq!(inspect(&cx).unwrap().runtime, tx.old.runtime);

        let tx = begin(&cx, &target);
        install(&cx, &tx).unwrap();
        fs::write(tx.old.runtime.join("index.js"), "manual change").unwrap();
        restore(&cx, &tx).unwrap();
        restore(&cx, &tx).unwrap();
        let previous = inspect(&cx).unwrap();
        assert!(previous.runtime.starts_with(cx.root.join("retained")));
        assert_eq!(previous.digest, tx.old.digest);
        assert_eq!(
            fs::read_to_string(tx.old.runtime.join("index.js")).unwrap(),
            "manual change"
        );
    }
}

#[test]
fn replaced_config_is_never_authorized_by_the_original_receipt() {
    let (_temp, cx, target) = pinned_fixture(2);
    let tx = begin(&cx, &target);
    let edit: Edit = serde_json::from_value(tx.data.clone()).unwrap();
    let installed = install(&cx, &tx).unwrap();
    let path = cx.home.join(CONFIG);
    let replacement = cx.home.join("replacement");
    fs::copy(&path, &replacement).unwrap();
    fs::rename(replacement, path).unwrap();
    let replaced = inspect(&cx).unwrap();
    assert_ne!(replaced.registration["id"], installed.registration["id"]);
    assert!(configured_target(&cx, &tx, &replaced, &edit).is_err());
    assert!(restore(&cx, &tx).is_err());
    assert_eq!(inspect(&cx).unwrap(), replaced);
}

#[test]
fn exact_pins_must_match_their_own_cache_and_lock() {
    for major in [1, 2] {
        let (_temp, cx, _) = pinned_fixture(major);
        let path = cx.home.join(CONFIG);
        let original = fs::read_to_string(&path).unwrap();
        let changed = original.replace("@2.2.3", "@2.0.0");
        fs::write(&path, &changed).unwrap();
        let cache = cx
            .home
            .join(".cache/opencode")
            .join(if major == 1 { "packages" } else { "npm" });
        fs::rename(cache.join(format!("{NPM}@2.2.3")), cache.join(format!("{NPM}@2.0.0"))).unwrap();
        assert_eq!(inspect(&cx).unwrap_err(), UNRESOLVED);
        assert_eq!(fs::read_to_string(path).unwrap(), changed);
    }
}

#[test]
fn adopts_upgrades_and_recovers_the_exact_resolution_without_npm() {
    for major in [1, 2] {
        let (_temp, mut cx, target) = fixture(major);
        let path = cx.home.join(CONFIG);
        let before = fs::read_to_string(&path).unwrap();
        let tx = begin(&cx, &target);
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
        assert!(!tx.data.to_string().contains("local/example"));
        install(&cx, &tx).unwrap();
        let active = inspect(&cx).unwrap();
        assert_eq!(active.runtime, target.join("plugins/timeline"));
        assert_eq!(active.digest, cx.release.digest);
        let url = Url::from_file_path(&active.runtime).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            before.replace(&format!(r#""{NPM}""#), &format!(r#""{url}""#))
        );

        package(&tx.old.runtime, "9.0.0", None);
        restore(&cx, &tx).unwrap();
        restore(&cx, &tx).unwrap();
        let previous = inspect(&cx).unwrap();
        assert_eq!(previous.digest, tx.old.digest);
        assert!(previous.runtime.starts_with(cx.root.join("retained")));
        assert_eq!(
            fs::read_to_string(previous.runtime.join("dist/index.js")).unwrap(),
            "2.2.3"
        );
        assert_eq!(
            fs::read_to_string(tx.old.runtime.join("dist/index.js")).unwrap(),
            "9.0.0"
        );

        install(&cx, &begin(&cx, &target)).unwrap();
        let second = cx.root.join("versions/second");
        package(&second.join("plugins/timeline"), "2.2.5", Some("second"));
        cx.release = Release::test(&second);
        let tx2 = begin(&cx, &second);
        install(&cx, &tx2).unwrap();
        assert_eq!(inspect(&cx).unwrap().version, "2.2.5");
        restore(&cx, &tx2).unwrap();
        assert_eq!(inspect(&cx).unwrap().runtime, active.runtime);
    }
}

#[test]
fn unresolved_pins_ranges_multiple_entries_and_shared_resolutions_stay_untouched() {
    let (_temp, cx, _target) = fixture(2);
    let path = cx.home.join(CONFIG);
    let original = fs::read_to_string(&path).unwrap();
    for text in [
        original.replace(NPM, "@ohmyc/timeline-plugin@2.2.3"),
        original.replace(NPM, "@ohmyc/timeline-plugin@^2"),
        original.replace(NPM, "@ohmyc/timeline-plugin@beta"),
        original.replace(NPM, "@ohmyc/timeline-plugin@2.2"),
        original.replace(NPM, "@ohmyc/timeline-plugin@2.2.3/../../custom"),
        original.replace("before", LATEST),
        original.replace("before", "file:///tmp/timeline"),
        format!(r#"{{"plugin":["{NPM}"],"plugin":[]}}"#),
        format!(r#"{{"plugin":[["{NPM}",{{"enabled":false}}]]}}"#),
    ] {
        fs::write(&path, &text).unwrap();
        assert!(inspect(&cx).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
    fs::write(&path, original.replace(NPM, LATEST)).unwrap();
    let installed = inspect(&cx).unwrap();
    let plugins = cx.home.join(".config/opencode/plugins");
    fs::create_dir(&plugins).unwrap();
    let extra = plugins.join("ohmyc-timeline.js");
    fs::write(&extra, "").unwrap();
    assert!(inspect(&cx).is_err());
    fs::remove_file(&extra).unwrap();
    let cache = Path::new(installed.registration["resolution"]["root"].as_str().unwrap());
    fs::create_dir(cache.with_file_name("2345")).unwrap();
    assert!(inspect(&cx).is_err());
    fs::remove_dir(cache.with_file_name("2345")).unwrap();
    fs::write(
        cache.join("package.json"),
        r#"{"dependencies":{"@ohmyc/timeline-plugin":"2.2.3","shared":"1"}}"#,
    )
    .unwrap();
    assert!(inspect(&cx).is_err());
    fs::remove_file(cache.join("package-lock.json")).unwrap();
    assert!(inspect(&cx).is_err());
}

#[test]
fn stale_authorization_never_replaces_edits_or_identical_reinstalls() {
    let (_temp, cx, target) = fixture(2);
    let path = cx.home.join(CONFIG);
    let tx = begin(&cx, &target);
    let edited = fs::read_to_string(&path)
        .unwrap()
        .replace("local/example", "new/example");
    fs::write(&path, &edited).unwrap();
    assert!(install(&cx, &tx).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);

    let tx = begin(&cx, &target);
    install(&cx, &tx).unwrap();
    let owned = inspect(&cx).unwrap();
    let copy = path.with_extension("new");
    fs::copy(&path, &copy).unwrap();
    fs::rename(&copy, &path).unwrap();
    assert_ne!(inspect(&cx).unwrap(), owned);
    assert!(restore(&cx, &tx).is_err());
    let manual = format!(r#"{{"plugins":["{NPM}@2.2.3"]}}"#);
    fs::write(&path, &manual).unwrap();
    assert!(restore(&cx, &tx).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), manual);
}

#[test]
fn linked_config_and_tampered_staging_never_replace_a_registration() {
    let (_temp, cx, target) = fixture(2);
    let tx = begin(&cx, &target);
    fs::write(target.join("plugins/timeline/index.js"), "modified").unwrap();
    assert!(install(&cx, &tx).is_err());
    assert_eq!(inspect(&cx).unwrap(), tx.old);
    let path = cx.home.join(CONFIG);
    let copy = path.with_extension("original");
    fs::rename(&path, &copy).unwrap();
    symlink(copy, path).unwrap();
    assert!(inspect(&cx).is_err());
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires the OpenCode CLI and unpacked release assets"]
fn cold_cache_loader_and_rollback() {
    exercise_loader(false, true);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires the OpenCode CLI, pinned 2.0.0 cache and unpacked release assets"]
fn pinned_cold_cache_loader_and_rollback() {
    exercise_loader(true, false);
    exercise_loader(true, true);
}

#[cfg(target_os = "macos")]
fn exercise_loader(pinned: bool, cold: bool) {
    fn input(key: &str) -> PathBuf {
        PathBuf::from(std::env::var_os(key).unwrap_or_else(|| panic!("Set {key}")))
            .canonicalize()
            .unwrap()
    }
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap().join("test home");
    let exe = home.join(".opencode/bin/opencode");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    symlink(input("OHMYC_OPENCODE_BINARY"), &exe).unwrap();
    let manifest = read_json(&input("OHMYC_TIMELINE_MANIFEST")).unwrap();
    let target = home
        .join(".ohmyc/test-updates/opencode/versions")
        .join(manifest["buildId"].as_str().unwrap());
    fs::create_dir_all(&target).unwrap();
    copy_tree(&input("OHMYC_TIMELINE_MARKETPLACE"), &target).unwrap();
    let mut cx = Context::test(&home, TimelineHost::Opencode, &target);
    assert_eq!(manifest["digest"], cx.release.digest);
    cx.release.legacy = serde_json::from_value(manifest["legacy"].clone()).unwrap();
    let v1 = host_major(&cx, "plugin").unwrap() == 1;
    let field = if v1 || pinned { "plugin" } else { "plugins" };
    let cfg = if pinned {
        home.join(CONFIG).with_extension("json")
    } else {
        home.join(CONFIG)
    };
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    let spec = if pinned { "@ohmyc/timeline-plugin@2.0.0" } else { NPM };
    let original = format!(r#"{{"$schema":"https://opencode.ai/config.json","{field}":["{spec}"]}}"#);
    fs::write(&cfg, &original).unwrap();
    let cache = home.join(".cache/opencode");
    let key = if pinned { spec } else { LATEST };
    let previous = if v1 {
        cache.join("packages").join(key)
    } else {
        cache.join("npm").join(key).join("1234")
    };
    fs::create_dir_all(&previous).unwrap();
    let fixture = if pinned {
        "OHMYC_OPENCODE_PINNED_CACHE"
    } else {
        "OHMYC_OPENCODE_NPM_CACHE"
    };
    copy_tree(&input(fixture), &previous).unwrap();
    let tmp = home.join("tmp");
    fs::create_dir(&tmp).unwrap();
    let offer = manager::apply(
        &home,
        cx.root.clone(),
        cx.host,
        TimelineAction::Check,
        Ok(cx.release.clone()),
    )
    .unwrap();
    assert_eq!(offer.state, TimelineState::Eligible, "{offer:?}");
    assert_eq!(offer.pinned, pinned);
    assert_eq!(fs::read_to_string(&cfg).unwrap(), original);
    let tx = begin(&cx, &target);
    install(&cx, &tx).unwrap();
    if cold {
        fs::rename(&cache, home.join("discarded-cache")).unwrap();
    }
    for phase in ["upgrade", "rollback"] {
        if phase == "rollback" {
            restore(&cx, &tx).unwrap();
            restore(&cx, &tx).unwrap();
            if pinned && !cold {
                assert_eq!(fs::read_to_string(&cfg).unwrap(), original);
            }
        }
        let active = inspect(&cx).unwrap();
        assert_eq!(is_pinned(&active), pinned && !cold && phase == "rollback");
        let expected = if phase == "upgrade" {
            &cx.release.digest
        } else {
            &tx.old.digest
        };
        assert_eq!(&active.digest, expected);
        let args = if v1 {
            ["--log-level", "DEBUG", "--print-logs", "debug", "config"].as_slice()
        } else {
            [
                "--log-level",
                "debug",
                "--print-logs",
                "debug",
                "agents",
                "--standalone",
            ]
            .as_slice()
        };
        let offline =
            r#"(version 1)(allow default)(deny network-outbound)(allow network-outbound (remote tcp "localhost:*"))"#;
        let out = Command::new("/usr/bin/sandbox-exec")
            .args(["-p", offline])
            .arg(&exe)
            .args(args)
            .current_dir(&home)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env("TMPDIR", &tmp)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_CACHE_HOME", home.join(".cache"))
            .env("XDG_STATE_HOME", home.join(".local/state"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
            .env("OPENCODE_DISABLE_AUTOUPDATE", "1")
            .env("OPENCODE_DISABLE_MODELS_FETCH", "1")
            .env("OPENCODE_DISABLE_DEFAULT_PLUGINS", "1")
            .env("OPENCODE_DISABLE_EXTERNAL_SKILLS", "1")
            .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
            .env("npm_config_offline", "true")
            .env("npm_config_registry", "http://127.0.0.1:1")
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{phase}: {err}");
        if !v1 {
            let entry = if phase == "rollback" && pinned {
                "dist/index.js"
            } else {
                "index.js"
            };
            let url = Url::from_file_path(active.runtime.join(entry)).unwrap();
            assert!(err.contains(&format!("entrypoint={url}")), "{phase}: {err}");
        }
        let db = home.join(".config/ohmyc");
        assert!(db.join("timeline.db").is_file(), "{phase}: {err}");
        fs::rename(db, home.join(phase)).unwrap();
        if cold {
            assert!(!cache.join("npm").exists() && !cache.join("packages").exists());
            fs::rename(&cache, home.join(format!("{phase}-cache"))).unwrap();
        }
        eprintln!("OpenCode v{} {spec} {phase} cold={cold}: OK", if v1 { 1 } else { 2 });
    }
}
