use super::*;
use jsonc_parser::{parse_to_ast, ParseOptions};
use serde_json::json;
use std::{io::Write, ops::Range};
use tauri::Url;

const NPM: &str = "@ohmyc/timeline-plugin";
const LATEST: &str = "@ohmyc/timeline-plugin@latest";
const MODULE: &str = "node_modules/@ohmyc/timeline-plugin";
const AMBIGUOUS: &str = "OpenCode has conflicting Timeline registrations. Keep this installation manual.";
const CHANGED: &str = "The OpenCode configuration or package changed. Your edits were preserved.";
const UNRESOLVED: &str = "Cannot verify a single installed OpenCode npm package and its lockfile.";
const UNSUPPORTED: &str = "OpenCode needs a supported local plugin loader to update and restore Timeline offline.";

struct Config {
    path: PathBuf,
    text: String,
    field: String,
    span: Range<usize>,
    spec: String,
}

fn pin(spec: &str) -> Option<&str> {
    let version = spec.strip_prefix(NPM)?.strip_prefix('@')?;
    semver::Version::parse(version).ok()?;
    Some(version)
}

pub(super) fn is_pinned(copy: &Installation) -> bool {
    copy.registration["spec"].as_str().and_then(pin).is_some()
}

// OpenCode loads a local directory's index.js. The 2.0 and 2.1 npm packages
// have only dist/index.js. Keep the original bytes and point at that directory.
fn loader_dir(runtime: &Path) -> Result<PathBuf, String> {
    if !runtime.join("dist/index.js").is_file() {
        return Err(UNSUPPORTED.into());
    }
    if runtime.join("index.js").is_file() {
        Ok(runtime.to_path_buf())
    } else if read_json(&runtime.join("package.json"))?["main"] == "dist/index.js" {
        Ok(runtime.join("dist"))
    } else {
        Err(UNSUPPORTED.into())
    }
}

impl Config {
    fn with_literal(&self, literal: &str) -> String {
        let mut text = self.text.clone();
        text.replace_range(self.span.clone(), literal);
        text
    }

    fn with_runtime(&self, runtime: &Path) -> Result<String, String> {
        let url = Url::from_file_path(loader_dir(runtime)?).map_err(|_| UNSUPPORTED)?;
        Ok(self.with_literal(&serde_json::to_string(url.as_str()).map_err(err)?))
    }
}

fn config(cx: &Context) -> Result<Config, String> {
    let dir = cx.home.join(".config/opencode");
    let options = ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_loose_object_property_names: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    let mut found = None;
    for name in ["opencode.json", "opencode.jsonc", "config.json"] {
        let path = dir.join(name);
        if !path.try_exists().map_err(err)? {
            continue;
        }
        identity(&path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if path.metadata().map_err(err)?.nlink() != 1 {
                return Err(AMBIGUOUS.into());
            }
        }
        let text = fs::read_to_string(&path).map_err(err)?;
        let parsed =
            parse_to_ast(&text, &Default::default(), &options).map_err(|_| "OpenCode configuration is invalid.")?;
        let obj = parsed.value.as_ref().and_then(|v| v.as_object()).ok_or(AMBIGUOUS)?;
        for key in ["plugin", "plugins"] {
            let mut fields = obj.properties.iter().filter(|p| p.name.as_str() == key);
            let Some(field) = fields.next() else {
                continue;
            };
            if fields.next().is_some() {
                return Err(AMBIGUOUS.into());
            }
            for item in &field.value.as_array().ok_or(AMBIGUOUS)?.elements {
                let spec = item
                    .as_string_lit()
                    .or_else(|| item.as_array()?.elements.first()?.as_string_lit())
                    .ok_or(AMBIGUOUS)?;
                let raw = spec.value.as_ref();
                if !raw.to_ascii_lowercase().contains("timeline") {
                    continue;
                }
                if item.as_string_lit().is_none() || found.is_some() || name == "config.json" {
                    return Err(AMBIGUOUS.into());
                }
                if !matches!(raw, NPM | LATEST) && pin(raw).is_none() && !raw.starts_with("file://") {
                    return Err("Custom OpenCode sources, tags and version ranges stay manual.".into());
                }
                found = Some(Config {
                    path: path.clone(),
                    text: text.clone(),
                    field: key.into(),
                    span: spec.range.start..spec.range.end,
                    spec: raw.into(),
                });
            }
        }
    }
    let cfg = found.ok_or("No user-level OpenCode Timeline entry found.")?;
    for path in [dir.join("plugin"), dir.join("plugins")] {
        if path.try_exists().map_err(err)? {
            identity(&path)?;
            for entry in fs::read_dir(path).map_err(err)? {
                if entry
                    .map_err(err)?
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("timeline")
                {
                    return Err(AMBIGUOUS.into());
                }
            }
        }
    }
    Ok(cfg)
}

fn host_major(cx: &Context, field: &str) -> Result<u64, String> {
    let mut cmd = cx.command("opencode")?;
    cmd.arg("--version");
    let out = output(cmd)?;
    let raw = String::from_utf8_lossy(&out.stdout);
    let v = semver::Version::parse(raw.trim().trim_start_matches("opencode ").trim_start_matches('v'))
        .map_err(|_| UNSUPPORTED)?;
    if out.status.success()
        && ((v.major == 1 && field == "plugin" && v >= semver::Version::new(1, 18, 29))
            || (v.major == 2 && v >= semver::Version::new(2, 0, 32)))
    {
        Ok(v.major)
    } else {
        Err(UNSUPPORTED.into())
    }
}

fn npm_resolution(cx: &Context, major: u64, spec: &str) -> Result<(PathBuf, Value), String> {
    let root = cx.home.join(".cache/opencode");
    let key = match spec {
        NPM | LATEST => LATEST,
        _ if pin(spec).is_some() => spec,
        _ => return Err(UNRESOLVED.into()),
    };
    let path = if major == 1 {
        root.join("packages").join(key)
    } else {
        let entries = fs::read_dir(root.join("npm").join(key))
            .map_err(|_| UNRESOLVED)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        let [entry] = entries.as_slice() else {
            return Err(UNRESOLVED.into());
        };
        if !entry.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            return Err(UNRESOLVED.into());
        }
        entry.path()
    };
    let runtime = path.join(MODULE);
    identity(&runtime).map_err(|_| UNRESOLVED)?;
    let version = read_json(&runtime.join("package.json"))?["version"]
        .as_str()
        .ok_or(UNRESOLVED)?
        .to_owned();
    let deps = json!({NPM:version});
    let manifest = path.join("package.json");
    let lock = path.join("package-lock.json");
    let ids = [identity(&manifest)?, identity(&lock)?];
    let packages = &read_json(&lock)?["packages"];
    let entries = packages.as_object().ok_or(UNRESOLVED)?;
    // OpenCode v1 can record the package relative to a different cache root.
    let (_, record) = entries
        .iter()
        .find(|(name, _)| Path::new(name).ends_with(MODULE))
        .ok_or(UNRESOLVED)?;
    if entries.len() != 2
        || pin(spec).is_some_and(|p| p != version)
        || packages[""]["dependencies"] != deps
        || read_json(&manifest)?["dependencies"] != deps
        || record["version"] != version
        || record["resolved"] != format!("https://registry.npmjs.org/{NPM}/-/timeline-plugin-{version}.tgz")
        || !record["integrity"].as_str().is_some_and(|s| s.starts_with("sha512-"))
    {
        return Err(UNRESOLVED.into());
    }
    Ok((
        runtime,
        json!({"root":path,"ids":ids,"manifest":hash(fs::read(manifest).map_err(err)?),"lock":hash(fs::read(lock).map_err(err)?)}),
    ))
}

fn check_local(cx: &Context, path: &Path) -> Result<(), String> {
    let mut parts = path.strip_prefix(&cx.root).map_err(|_| AMBIGUOUS)?.components();
    if !matches!(
        parts.next().and_then(|p| p.as_os_str().to_str()),
        Some("versions" | "retained")
    ) || !matches!(parts.next(), Some(std::path::Component::Normal(_)))
        || parts.as_path() != Path::new("plugins/timeline")
    {
        return Err(AMBIGUOUS.into());
    }
    identity(path)?;
    Ok(())
}

pub(super) fn configured(cx: &Context) -> bool {
    config(cx).is_ok()
}

pub(super) fn inspect(cx: &Context) -> Result<Installation, String> {
    let cfg = config(cx)?;
    let major = host_major(cx, &cfg.field)?;
    let (runtime, resolution, source) = if !cfg.spec.starts_with("file://") {
        let (path, resolution) = npm_resolution(cx, major, &cfg.spec)?;
        loader_dir(&path)?;
        (path, resolution, "OpenCode npm")
    } else {
        let mut path = Url::parse(&cfg.spec)
            .map_err(err)?
            .to_file_path()
            .map_err(|_| AMBIGUOUS)?;
        if path.ends_with("dist") {
            path.pop();
        }
        check_local(cx, &path)?;
        if cfg.text != cfg.with_runtime(&path)? {
            return Err(AMBIGUOUS.into());
        }
        (path, Value::Null, "OhMyC local package")
    };
    let mut registration = json!({
        "path":cfg.path,"id":identity(&cfg.path)?,"hash":hash(&cfg.text),
        "field":cfg.field,"spec":cfg.spec,"resolution":resolution,"major":major
    });
    if pin(&cfg.spec).is_some() {
        registration["pinLiteral"] = json!(&cfg.text[cfg.span]);
    }
    installation(&runtime, source.into(), registration)
}

fn retain(cx: &Context, old: &Installation) -> Result<PathBuf, String> {
    let resolution = &old.registration["resolution"];
    if resolution.is_null() {
        check_local(cx, &old.runtime)?;
        return Ok(old.runtime.clone());
    }
    if !cx.release.known(&old.digest) {
        return Err("The installed OpenCode package is not a verified build.".into());
    }
    let root = cx.root.join("retained");
    fs::create_dir_all(&root).map_err(err)?;
    identity(&root)?;
    let dest = root.join(hash(serde_json::to_vec(&old.registration).map_err(err)?));
    if !dest.try_exists().map_err(err)? {
        let stage = tempfile::tempdir_in(&root).map_err(err)?;
        let runtime = stage.path().join("plugins/timeline");
        fs::create_dir_all(&runtime).map_err(err)?;
        copy_tree(&old.runtime, &runtime)?;
        let mut registration = fs::File::create_new(stage.path().join("registration.json")).map_err(err)?;
        serde_json::to_writer(&mut registration, &old.registration).map_err(err)?;
        registration.sync_all().map_err(err)?;
        let src = Path::new(resolution["root"].as_str().ok_or(UNRESOLVED)?);
        for name in ["package.json", "package-lock.json"] {
            let path = stage.path().join(name);
            fs::copy(src.join(name), &path).map_err(err)?;
            sync_staged(&path)?;
        }
        fs::rename(stage.path(), &dest).map_err(err)?;
    }
    if read_json(&dest.join("registration.json"))? != old.registration
        || resolution["manifest"] != hash(fs::read(dest.join("package.json")).map_err(err)?)
        || resolution["lock"] != hash(fs::read(dest.join("package-lock.json")).map_err(err)?)
    {
        return Err(UNRESOLVED.into());
    }
    Ok(dest.join("plugins/timeline"))
}

#[derive(Serialize, Deserialize)]
struct Edit {
    target_dir: String,
    target_digest: String,
    previous: PathBuf,
    previous_dir: String,
}

pub(super) fn prepare(cx: &Context, old: &Installation, target: &Path) -> Result<Value, String> {
    if inspect(cx)? != *old {
        return Err(CHANGED.into());
    }
    let next = target.join("plugins/timeline");
    check_local(cx, &next)?;
    cx.release.check(target)?;
    let previous = retain(cx, old)?;
    check_local(cx, &previous)?;
    if tree_digest(&previous)? != old.digest {
        return Err(CHANGED.into());
    }
    serde_json::to_value(Edit {
        target_dir: identity(&next)?,
        target_digest: cx.release.digest.clone(),
        previous_dir: identity(&previous)?,
        previous,
    })
    .map_err(err)
}

fn config_receipt(tx: &Transaction, file: &Path, text: &str) -> Result<Value, String> {
    Ok(json!([
        hash(serde_json::to_vec(tx).map_err(err)?),
        physical_id(file)?,
        hash(text)
    ]))
}

fn original_pin(cx: &Context, old: &Installation, major: u64) -> Option<String> {
    let registration = &old.registration;
    let literal = registration["pinLiteral"].as_str()?;
    let spec = registration["spec"].as_str()?;
    pin(spec)?;
    let (path, resolution) = npm_resolution(cx, major, spec).ok()?;
    if path != old.runtime
        || resolution != registration["resolution"]
        || identity(&path).ok()? != old.directory
        || tree_digest(&path).ok()? != old.digest
    {
        return None;
    }
    Some(literal.to_owned())
}

enum Change {
    Install,
    Recover,
}

fn publish(cx: &Context, tx: &Transaction, current: &Installation, edit: &Edit, change: Change) -> Result<(), String> {
    let cfg = config(cx)?;
    let next = tx.target.join("plugins/timeline");
    let (text, receipt) = match change {
        Change::Install => (cfg.with_runtime(&next)?, "configured.json"),
        Change::Recover => {
            let major = current.registration["major"].as_u64().ok_or(CHANGED)?;
            let text = if let Some(literal) = original_pin(cx, &tx.old, major) {
                let text = cfg.with_literal(&literal);
                if tx.old.registration["hash"] != hash(&text) {
                    return Err(CHANGED.into());
                }
                text
            } else {
                cfg.with_runtime(&edit.previous)?
            };
            (text, "recovered.json")
        }
    };
    let dir = cfg.path.parent().ok_or(CHANGED)?;
    let mut out = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
    out.write_all(text.as_bytes()).map_err(err)?;
    out.as_file()
        .set_permissions(cfg.path.metadata().map_err(err)?.permissions())
        .map_err(err)?;
    out.as_file().sync_all().map_err(err)?;
    let mut marker = tempfile::NamedTempFile::new_in(&cx.root).map_err(err)?;
    serde_json::to_writer(&mut marker, &config_receipt(tx, out.path(), &text)?).map_err(err)?;
    marker.as_file().sync_all().map_err(err)?;
    marker.persist(cx.root.join(receipt)).map_err(err)?;
    #[cfg(unix)]
    fs::File::open(&cx.root).and_then(|f| f.sync_all()).map_err(err)?;
    if inspect(cx)? != *current
        || identity(&next)? != edit.target_dir
        || tree_digest(&next)? != edit.target_digest
        || identity(&edit.previous)? != edit.previous_dir
        || tree_digest(&edit.previous)? != tx.old.digest
    {
        return Err(CHANGED.into());
    }
    cx.guard()?;
    if current.registration["path"] != json!(cfg.path)
        || current.registration["id"] != identity(&cfg.path)?
        || current.registration["hash"] != hash(&cfg.text)
        || fs::read_to_string(&cfg.path).map_err(err)? != cfg.text
    {
        return Err(CHANGED.into());
    }
    out.persist(&cfg.path).map_err(err)?;
    #[cfg(unix)]
    fs::File::open(dir).and_then(|f| f.sync_all()).map_err(err)?;
    Ok(())
}

fn verified_config(cx: &Context, tx: &Transaction, copy: &Installation, receipt: &str) -> Result<bool, String> {
    let cfg = config(cx)?;
    Ok(tx.old.registration["path"] == json!(cfg.path)
        && copy.registration["id"] == identity(&cfg.path)?
        && copy.registration["hash"] == hash(&cfg.text)
        && read_json(&cx.root.join(receipt))? == config_receipt(tx, &cfg.path, &cfg.text)?)
}

fn configured_target(cx: &Context, tx: &Transaction, copy: &Installation, edit: &Edit) -> Result<(), String> {
    if copy.runtime != tx.target.join("plugins/timeline")
        || copy.directory != edit.target_dir
        || copy.digest != edit.target_digest
        || !verified_config(cx, tx, copy, "configured.json")?
    {
        return Err(CHANGED.into());
    }
    Ok(())
}

pub(super) fn install(cx: &Context, tx: &Transaction) -> Result<Installation, String> {
    let edit: Edit = serde_json::from_value(tx.data.clone()).map_err(err)?;
    let next = tx.target.join("plugins/timeline");
    check_local(cx, &next)?;
    cx.release.check(&tx.target)?;
    publish(cx, tx, &tx.old, &edit, Change::Install)?;
    let installed = inspect(cx)?;
    configured_target(cx, tx, &installed, &edit)?;
    Ok(installed)
}

fn recovered(copy: &Installation, old: &Installation, edit: &Edit) -> bool {
    copy.digest == old.digest
        && ((copy.runtime == edit.previous && copy.directory == edit.previous_dir)
            || (is_pinned(old)
                && copy.directory == old.directory
                && copy.registration["hash"] == old.registration["hash"]
                && copy.registration["resolution"] == old.registration["resolution"]))
}

pub(super) fn restore(cx: &Context, tx: &Transaction) -> Result<Installation, String> {
    let edit: Edit = serde_json::from_value(tx.data.clone()).map_err(err)?;
    let installed = inspect(cx)?;
    if installed == tx.old {
        return Ok(installed);
    }
    check_local(cx, &edit.previous)?;
    if recovered(&installed, &tx.old, &edit) && verified_config(cx, tx, &installed, "recovered.json")? {
        return Ok(installed);
    }
    configured_target(cx, tx, &installed, &edit)?;
    publish(cx, tx, &installed, &edit, Change::Recover)?;
    let restored = inspect(cx)?;
    if !recovered(&restored, &tx.old, &edit) || !verified_config(cx, tx, &restored, "recovered.json")? {
        return Err(CHANGED.into());
    }
    Ok(restored)
}

#[cfg(all(test, unix))]
pub(in crate::timeline) mod tests;
