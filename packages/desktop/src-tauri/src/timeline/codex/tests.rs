use super::*;

fn fixture(root: &Path, version: &str, managed: bool) {
    let plugin = root.join("plugins/timeline");
    for path in [
        root.join(".agents/plugins"),
        plugin.join(".codex-plugin"),
        plugin.join("hooks"),
        plugin.join("dist/codex"),
    ] {
        fs::create_dir_all(path).unwrap();
    }
    fs::write(
        root.join(".agents/plugins/marketplace.json"),
        json!({
            "name":"ohmyc","plugins":[{"name":"timeline","source":{"source":"local","path":"./plugins/timeline"},
                "policy":{"installation":"AVAILABLE","authentication":"ON_INSTALL"},"category":"Productivity"}]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        plugin.join(".codex-plugin/plugin.json"),
        json!({"name":"timeline","version":format!("{version}+codex.1")}).to_string(),
    )
    .unwrap();
    fs::write(
        plugin.join("package.json"),
        json!({"name":"@ohmyc/timeline-plugin","version":version}).to_string(),
    )
    .unwrap();
    fs::write(plugin.join("hooks/hooks.json"), json!({"hooks":{}}).to_string()).unwrap();
    fs::write(
        plugin.join("dist/codex/assistant.mjs"),
        format!("export const version = '{version}'"),
    )
    .unwrap();
    if managed {
        fs::write(
            plugin.join(".ohmyc-build.json"),
            json!({"buildId":version.replace('.',"-")}).to_string(),
        )
        .unwrap();
    }
}

fn setup(home: &Path) -> (Context, PathBuf) {
    let target = home
        .canonicalize()
        .unwrap()
        .join(".ohmyc/test-updates/codex/versions/2-2-3");
    fixture(&target, "2.2.3", true);
    let cx = Context::test(home, TimelineHost::Codex, &target);
    (cx, target)
}

pub(in crate::timeline) fn seed(cx: &Context) {
    let repo = cx.home.join("initial");
    fixture(&repo, "2.2.2", false);
    register(cx, repo);
}

pub(in crate::timeline) fn seed_release(cx: &Context, package: &Path, marketplace: &Path) {
    let repo = cx.home.join("initial");
    fs::create_dir_all(repo.join(".agents/plugins")).unwrap();
    fs::copy(
        marketplace.join(".agents/plugins/marketplace.json"),
        repo.join(".agents/plugins/marketplace.json"),
    )
    .unwrap();
    let dir = repo.join("plugins/timeline");
    fs::create_dir_all(&dir).unwrap();
    copy_tree(package, &dir).unwrap();
    register(cx, repo);
}

fn register(cx: &Context, repo: PathBuf) {
    git(cx, &repo, &["init", "-b", "main"]).unwrap();
    git(cx, &repo, &["add", "."]).unwrap();
    git(
        cx,
        &repo,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-m",
            "initial",
        ],
    )
    .unwrap();
    let revision = git(cx, &repo, &["rev-parse", "HEAD"]).unwrap();
    let bundle = cx.root.join("previous.bundle");
    git(
        cx,
        &repo,
        &["bundle", "create", bundle.to_str().unwrap(), "HEAD", "refs/heads/main"],
    )
    .unwrap();
    let manifest = Market::read(
        &repo,
        Source::Official {
            revision,
            main: true,
            tags: hash(""),
        },
    )
    .unwrap();
    fs::create_dir(cx.home.join(".codex")).unwrap();
    let cli = Cli::user(cx);
    cli.add(&manifest, Some(&hash(fs::read(bundle).unwrap()))).unwrap();
    cli.install(&manifest).unwrap();
}

pub(in crate::timeline) fn interrupt(cx: &Context, tx: &Transaction, after_add: bool) {
    let cli = Cli::user(cx);
    cli.remove().unwrap();
    if after_add {
        cli.add(&Market::local(cx, &tx.target).unwrap(), None).unwrap();
    }
}

fn begin(cx: &Context, target: &Path) -> Transaction {
    let old = inspect(cx).unwrap();
    Transaction {
        data: prepare(cx, &old, target).unwrap(),
        old,
        target: target.to_path_buf(),
    }
}

#[test]
fn codex_rejects_extra_plugins_external_sources_and_malformed_versions() {
    let temp = tempfile::tempdir().unwrap();
    let (cx, target) = setup(temp.path());
    assert!(Market::local(&cx, &target).is_ok());
    fixture(&cx.home.join("other"), "2.2.3", true);
    assert!(Market::local(&cx, &cx.home.join("other")).is_err());
    fixture(&target, "../../other", true);
    assert!(Market::local(&cx, &target).is_err());
    fixture(&target, "2.2.3", true);
    let path = target.join(".agents/plugins/marketplace.json");
    let mut manifest = read_json(&path).unwrap();
    manifest["plugins"][0]["policy"]["authentication"] = json!("ON_USE");
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(Market::local(&cx, &target).is_err());
    manifest["plugins"][0]["policy"]["authentication"] = json!("ON_INSTALL");
    manifest["plugins"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"other"}));
    fs::write(path, manifest.to_string()).unwrap();
    assert!(Market::local(&cx, &target).is_err());
}

#[test]
#[ignore = "requires Codex CLI with plugin marketplace commands and Git"]
fn recovery_does_not_authorize_an_external_reinstall() {
    let temp = tempfile::tempdir().unwrap();
    let (cx, target) = setup(temp.path());
    seed(&cx);
    let tx = begin(&cx, &target);
    restore(&cx, &tx).unwrap();
    let runtime = &tx.old.runtime;
    let moved = cx.home.join("old-cache");
    fs::rename(runtime, &moved).unwrap();
    fs::create_dir(runtime).unwrap();
    copy_tree(&moved, runtime).unwrap();
    let external = inspect(&cx).unwrap();
    assert_ne!(external.directory, tx.old.directory);
    assert_eq!(external.digest, tx.old.digest);
    assert!(restore(&cx, &tx).is_err());
    assert_eq!(inspect(&cx).unwrap(), external);
}

#[test]
#[ignore = "requires Codex CLI with plugin marketplace commands and Git"]
fn protects_extra_git_refs_and_retains_tags_offline() {
    let temp = tempfile::tempdir().unwrap();
    let (cx, target) = setup(temp.path());
    seed(&cx);
    let repo = cx.home.join(CHECKOUT);
    git(&cx, &repo, &["update-ref", "refs/notes/local", "HEAD"]).unwrap();
    assert!(inspect(&cx).is_err());
    git(&cx, &repo, &["update-ref", "-d", "refs/notes/local"]).unwrap();
    git(&cx, &repo, &["tag", "local"]).unwrap();
    let tx = begin(&cx, &target);
    interrupt(&cx, &tx, true);
    restore(&cx, &tx).unwrap();
    assert_eq!(git(&cx, &repo, &["tag", "--list"]).unwrap(), "local");
}

#[test]
#[ignore = "requires Codex CLI with plugin marketplace commands and Git"]
fn switches_offline_and_recovers_both_registration_gaps() {
    let temp = tempfile::Builder::new()
        .prefix("Codex Application Support ")
        .tempdir()
        .unwrap();
    let (mut cx, target) = setup(temp.path());
    super::seed(&cx);
    let initial = inspect(&cx).unwrap();
    let config = cx.home.join(".codex/config.toml");
    let raw = fs::read_to_string(&config).unwrap();
    for modified in [
        raw.replace("enabled = true", "enabled = false"),
        raw.replace("ref = \"main\"", "ref = \"1.0.0\""),
        raw.replace(OFFICIAL, "https://example.invalid/market.git"),
    ] {
        fs::write(&config, &modified).unwrap();
        assert!(inspect(&cx).is_err());
        assert_eq!(fs::read_to_string(&config).unwrap(), modified);
    }
    fs::write(&config, &raw).unwrap();
    for replaced in [false, true] {
        let tx = begin(&cx, &target);
        super::interrupt(&cx, &tx, replaced);
        assert!(needs_restore(&cx, &tx));
        restore(&cx, &tx).unwrap();
        assert!(!needs_restore(&cx, &tx));
        let restored = inspect(&cx).unwrap();
        assert_eq!(restored.digest, initial.digest);
        assert_eq!(restored.source, OFFICIAL);
        assert_eq!(restored.registration["market"], initial.registration["market"]);
        restore(&cx, &tx).unwrap();
        assert_eq!(inspect(&cx).unwrap(), restored);
    }

    let tx = begin(&cx, &target);
    let backup = cx.root.join("previous.bundle");
    let original_bundle = fs::read(&backup).unwrap();
    fs::write(&backup, b"incomplete snapshot").unwrap();
    assert!(install(&cx, &tx).is_err());
    assert_eq!(inspect(&cx).unwrap(), tx.old);
    fs::write(&backup, original_bundle).unwrap();
    install(&cx, &tx).unwrap();
    let managed = inspect(&cx).unwrap();
    assert_eq!(managed.digest, cx.release.digest);
    assert_eq!(managed.build_id.as_deref(), Some("2-2-3"));
    assert!(!needs_restore(&cx, &tx));
    let next = cx.root.join("versions/2-2-4");
    fixture(&next, "2.2.4", true);
    cx.release = Release::test(&next);
    let later = begin(&cx, &next);
    install(&cx, &later).unwrap();
    let live = inspect(&cx).unwrap();
    assert_eq!(live.digest, cx.release.digest);
    assert_eq!(live.version, "2.2.4");
    let hook = live.runtime.join("dist/codex/assistant.mjs");
    let contents = fs::read(&hook).unwrap();
    fs::write(&hook, b"local change").unwrap();
    assert!(restore(&cx, &later).is_err());
    assert_eq!(fs::read(&hook).unwrap(), b"local change");
    fs::write(&hook, contents).unwrap();
    restore(&cx, &later).unwrap();
    assert_eq!(inspect(&cx).unwrap().digest, managed.digest);
    restore(&cx, &tx).unwrap();
    assert_eq!(inspect(&cx).unwrap().digest, initial.digest);
}
