use super::*;
use serde_json::json;

const OFFICIAL: &str = "https://github.com/JiangWeixian/ohmyc-plugins.git";
const PLUGIN: &str = "timeline@ohmyc";
const CHECKOUT: &str = ".codex/.tmp/marketplaces/ohmyc";
const CACHE: &str = ".codex/plugins/cache/ohmyc/timeline";
const CONFLICT: &str = "The Codex marketplace or its Timeline installation changed. Check the registration in Codex.";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
enum Source {
    Official { revision: String, main: bool, tags: String },
    Managed { root: PathBuf, digest: String },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Market {
    source: Source,
    version: String,
    digest: String,
}

#[derive(Deserialize, Serialize)]
struct Registration {
    market: Market,
    directory: String,
    cli: Value,
}

#[derive(Deserialize, Serialize)]
struct Recovery {
    target: Registration,
    bundle: Option<String>,
}

struct Cli<'a> {
    cx: &'a Context,
    home: &'a Path,
}

fn git(cx: &Context, root: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = cx.command("git")?;
    cmd.current_dir(root)
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            if cfg!(windows) {
                "core.hooksPath=NUL"
            } else {
                "core.hooksPath=/dev/null"
            },
        ])
        .args(args);
    let output = output(cmd)?;
    if !output.status.success() {
        return Err("Codex needs a restorable, clean checkout of the official marketplace.".into());
    }
    Ok(String::from_utf8(output.stdout).map_err(err)?.trim_end().to_owned())
}

fn official(cx: &Context, root: &Path, main: bool) -> Result<Source, String> {
    identity(&root.join(".git"))?;
    let revision = git(cx, root, &["rev-parse", "HEAD"])?;
    if git(cx, root, &["config", "--local", "--get", "remote.origin.url"])? != OFFICIAL
        || git(cx, root, &["symbolic-ref", "HEAD"])? != "refs/heads/main"
        || git(cx, root, &["for-each-ref", "--format=%(refname)"])?
            .lines()
            .any(|name| {
                name != "refs/heads/main"
                    && !name.starts_with("refs/remotes/origin/")
                    && !name.starts_with("refs/tags/")
            })
        || git(cx, root, &["rev-parse", "refs/heads/main"])? != revision
        || git(cx, root, &["rev-parse", "refs/remotes/origin/main"])? != revision
    {
        return Err("Only a Codex marketplace tracking the official main branch can be managed.".into());
    }
    let edits = git(
        cx,
        root,
        &["status", "--porcelain", "--ignored", "--untracked-files=all"],
    )?;
    if !edits.is_empty() {
        let marker = root.join(".codex-marketplace-install.json");
        if edits != "?? .codex-marketplace-install.json"
            || identity(&marker).is_err()
            || read_json(&marker)?
                != json!({"source_type":"git","source":OFFICIAL,"ref_name":main.then_some("main"),"sparse_paths":[],"revision":revision})
        {
            return Err("The Codex checkout contains local changes.".into());
        }
    }
    let tags = hash(git(
        cx,
        root,
        &["for-each-ref", "--format=%(refname) %(objectname)", "refs/tags"],
    )?);
    Ok(Source::Official { revision, main, tags })
}

impl Market {
    fn read(root: &Path, source: Source) -> Result<Self, String> {
        let descriptor = root.join(".agents/plugins/marketplace.json");
        identity(&descriptor)?;
        let manifest = read_json(&descriptor)?;
        let plugins = manifest["plugins"].as_array().ok_or(CONFLICT)?;
        let package = root.join("plugins/timeline");
        identity(&package)?;
        let metadata = package.join(".codex-plugin/plugin.json");
        identity(&metadata)?;
        let plugin = read_json(&metadata)?;
        if manifest["name"] != "ohmyc"
            || plugins.len() != 1
            || plugins[0]["name"] != "timeline"
            || plugins[0]["source"] != json!({"source":"local","path":"./plugins/timeline"})
            || plugins[0]["policy"] != json!({"installation":"AVAILABLE","authentication":"ON_INSTALL"})
            || plugin["name"] != "timeline"
        {
            return Err("Only a Timeline-only OhMyC marketplace can be managed.".into());
        }
        let version = plugin["version"].as_str().ok_or(CONFLICT)?;
        if version.is_empty()
            || !version.starts_with(|c: char| c.is_ascii_digit())
            || !version
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".+-".contains(&c))
        {
            return Err("Unsupported Codex plugin version.".into());
        }
        Ok(Self {
            source,
            version: version.into(),
            digest: tree_digest(&package)?,
        })
    }

    fn local(cx: &Context, root: &Path) -> Result<Self, String> {
        if root.parent() != Some(cx.root.join("versions").as_path()) {
            return Err("This local Codex marketplace is managed outside OhMyC.".into());
        }
        identity(root)?;
        Self::read(
            root,
            Source::Managed {
                root: root.into(),
                digest: tree_digest(root)?,
            },
        )
    }

    fn root(&self, home: &Path) -> PathBuf {
        match &self.source {
            Source::Managed { root, .. } => root.clone(),
            Source::Official { .. } => home.join(CHECKOUT),
        }
    }

    fn provenance(&self) -> Value {
        match &self.source {
            Source::Managed { root, .. } => json!({"sourceType":"local","source":root}),
            Source::Official { .. } => json!({"sourceType":"git","source":OFFICIAL}),
        }
    }
}

fn verified_bundle(cx: &Context, expected: &str) -> Result<PathBuf, String> {
    let path = cx.root.join("previous.bundle");
    identity(&path)?;
    if hash(fs::read(&path).map_err(err)?) != expected {
        return Err("The backup of the previous Codex marketplace changed.".into());
    }
    Ok(path)
}

impl<'a> Cli<'a> {
    fn user(cx: &'a Context) -> Self {
        Self { cx, home: &cx.home }
    }

    fn run(&self, args: &[&str], bundle: Option<&str>) -> Result<Value, String> {
        let mut cmd = self.cx.command("codex")?;
        cmd.current_dir(self.home)
            .env("HOME", self.home)
            .env("USERPROFILE", self.home)
            .env("CODEX_HOME", self.home.join(".codex"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .env("GIT_ALLOW_PROTOCOL", "file");
        if let Some(expected) = bundle {
            let path = verified_bundle(self.cx, expected)?;
            // A local Git bundle keeps the original URL and branch even when upstream has advanced.
            cmd.env("GIT_CONFIG_COUNT", "1")
                .env("GIT_CONFIG_KEY_0", format!("url.{}.insteadOf", path.display()))
                .env("GIT_CONFIG_VALUE_0", OFFICIAL);
        }
        if self.home == self.cx.home && !matches!(args, ["list", ..] | ["marketplace", "list"]) {
            self.cx.guard()?;
        }
        cmd.arg("plugin").args(args).arg("--json");
        let output = output(cmd)?;
        if !output.status.success() {
            return Err("Codex could not complete the plugin command. Check the CLI and hook trust in Codex.".into());
        }
        serde_json::from_slice(&output.stdout).map_err(|_| "Unsupported Codex plugin command output.".into())
    }

    fn registered(&self) -> Result<Option<Market>, String> {
        let config = self.home.join(".codex/config.toml");
        if !config.exists() {
            return Err("Timeline is not registered in Codex.".into());
        }
        identity(&config)?;
        let cfg = fs::read_to_string(config)
            .map_err(err)?
            .parse::<toml::Table>()
            .map_err(|_| "Cannot read Codex settings.")?;
        let plugins = cfg
            .get("plugins")
            .and_then(|v| v.as_table())
            .ok_or("Timeline is not registered in Codex.")?;
        let plugin = plugins
            .get(PLUGIN)
            .and_then(|v| v.as_table())
            .ok_or("Timeline is not registered in Codex.")?;
        if plugin.get("enabled").and_then(|v| v.as_bool()) != Some(true) {
            return Err("Timeline is disabled in Codex.".into());
        }
        if plugin.len() != 1
            || plugins
                .keys()
                .any(|k| k != PLUGIN && (k.ends_with("@ohmyc") || k.starts_with("timeline@")))
        {
            return Err("There is a pin, custom setting or conflicting Codex plugin.".into());
        }
        let entry = cfg.get("marketplaces").and_then(|v| v.get("ohmyc"));
        let listing = self.run(&["marketplace", "list"], None)?;
        let mut rows = listing["marketplaces"]
            .as_array()
            .ok_or(CONFLICT)?
            .iter()
            .filter(|m| m["name"] == "ohmyc");
        let Some(row) = rows.next() else {
            return if entry.is_none() {
                Ok(None)
            } else {
                Err(CONFLICT.into())
            };
        };
        let settings = entry.and_then(|v| v.as_table()).ok_or(CONFLICT)?;
        let root = Path::new(row["root"].as_str().ok_or(CONFLICT)?);
        let source = &row["marketplaceSource"];
        if rows.next().is_some()
            || settings.keys().any(|key| {
                !matches!(
                    key.as_str(),
                    "source" | "source_type" | "ref" | "last_updated" | "last_revision"
                )
            })
            || settings.get("source").and_then(|v| v.as_str()) != source["source"].as_str()
            || settings.get("source_type").and_then(|v| v.as_str()) != source["sourceType"].as_str()
        {
            return Err(CONFLICT.into());
        }
        let market = match source["sourceType"].as_str() {
            Some("git") if source["source"] == OFFICIAL && root == self.home.join(CHECKOUT) => {
                let main = settings.contains_key("ref");
                if main && settings["ref"].as_str() != Some("main") {
                    return Err("Codex tracks a pinned marketplace revision.".into());
                }
                Market::read(root, official(self.cx, root, main)?)?
            }
            Some("local") if !settings.contains_key("ref") => Market::local(self.cx, root)?,
            _ => return Err("Codex uses a different marketplace source.".into()),
        };
        if market.provenance() != *source {
            return Err(CONFLICT.into());
        }
        Ok(Some(market))
    }

    fn inspect(&self) -> Result<Installation, String> {
        let market = self.registered()?.ok_or("The OhMyC marketplace is missing in Codex.")?;
        let root = market.root(self.home);
        let listing = self.run(&["list", "--marketplace", "ohmyc"], None)?;
        let [row] = listing["installed"].as_array().ok_or(CONFLICT)?.as_slice() else {
            return Err("Codex has no unique installed Timeline plugin.".into());
        };
        if row["pluginId"] != PLUGIN
            || row["installed"] != true
            || row["enabled"] != true
            || row["installPolicy"] != "AVAILABLE"
            || row["authPolicy"] != "ON_INSTALL"
            || row["source"].as_object().is_none_or(|source| source.len() != 2)
            || row["source"]["source"] != "local"
            || row["source"]["path"].as_str().map(Path::new) != Some(root.join("plugins/timeline").as_path())
            || row["version"] != market.version
            || row["marketplaceSource"] != market.provenance()
        {
            return Err(CONFLICT.into());
        }
        let runtime = self.home.join(CACHE).join(&market.version);
        let source = market.provenance()["source"].as_str().ok_or(CONFLICT)?.to_owned();
        let reg = Registration {
            market: market.clone(),
            directory: identity(&root)?,
            cli: row.clone(),
        };
        let result = installation(&runtime, source, serde_json::to_value(reg).map_err(err)?)?;
        if result.digest != market.digest || fs::read_dir(self.home.join(CACHE)).map_err(err)?.count() != 1 {
            return Err("The Codex plugin has local changes or multiple installed versions.".into());
        }
        Ok(result)
    }

    fn add(&self, market: &Market, bundle: Option<&str>) -> Result<(), String> {
        match &market.source {
            Source::Official { main, .. } => {
                if self.home.join(CHECKOUT).try_exists().map_err(err)? {
                    return Err(CONFLICT.into());
                }
                let mut args = vec!["marketplace", "add", OFFICIAL];
                if *main {
                    args.extend(["--ref", "main"]);
                }
                self.run(&args, Some(bundle.ok_or(CONFLICT)?))?;
            }
            Source::Managed { root, .. } => {
                if Market::local(self.cx, root)? != *market {
                    return Err(CONFLICT.into());
                }
                self.run(&["marketplace", "add", root.to_str().ok_or(CONFLICT)?], None)?;
            }
        }
        Ok(())
    }

    fn install(&self, market: &Market) -> Result<Installation, String> {
        let result = self.run(&["add", PLUGIN], None)?;
        let installed = self.inspect()?;
        if result["installedPath"].as_str().map(Path::new) != Some(installed.runtime.as_path())
            || result["pluginId"] != PLUGIN
            || result["version"] != market.version
            || installed.digest != market.digest
        {
            return Err("Codex did not activate the expected Timeline files.".into());
        }
        Ok(installed)
    }

    fn remove(&self) -> Result<(), String> {
        self.run(&["marketplace", "remove", "ohmyc"], None)?;
        if self.registered()?.is_some() {
            return Err(CONFLICT.into());
        }
        Ok(())
    }

    fn verify_cache(&self, from: &Market, to: &Market) -> Result<Option<String>, String> {
        let cache = self.home.join(CACHE);
        if !cache.try_exists().map_err(err)? {
            return Ok(None);
        }
        identity(&cache)?;
        let mut entries = fs::read_dir(&cache).map_err(err)?;
        if let Some(entry) = entries.next() {
            let path = entry.map_err(err)?.path();
            let digest = tree_digest(&path)?;
            if entries.next().is_some()
                || ![from, to]
                    .iter()
                    .any(|m| path == cache.join(&m.version) && digest == m.digest)
            {
                return Err(CONFLICT.into());
            }
            return identity(&path).map(Some);
        }
        Ok(None)
    }

    fn switch(&self, from: &Market, to: &Market, bundle: Option<&str>) -> Result<Installation, String> {
        let cache = self.verify_cache(from, to)?;
        if let Some(current) = self.registered()? {
            if &current == from {
                self.remove()?;
            } else if &current != to {
                return Err(CONFLICT.into());
            } else if self.inspect().is_ok() {
                // Only restore() can accept an existing copy, after checking its identity.
                return Err(CONFLICT.into());
            }
        }
        if self.registered()?.is_none() {
            self.add(to, bundle)?;
        }
        if self.registered()?.as_ref() != Some(to) || self.verify_cache(from, to)? != cache {
            return Err(CONFLICT.into());
        }
        self.install(to)
    }
}

pub(super) fn inspect(cx: &Context) -> Result<Installation, String> {
    Cli::user(cx).inspect()
}

pub(super) fn prepare(cx: &Context, old: &Installation, target: &Path) -> Result<Value, String> {
    let previous: Registration = serde_json::from_value(old.registration.clone()).map_err(err)?;
    cx.release.check(target)?;
    let next = Market::local(cx, target)?;
    let dir = tempfile::tempdir_in(&cx.root).map_err(err)?;
    let bundle = if matches!(previous.market.source, Source::Official { .. }) {
        let path = dir.path().join("previous.bundle");
        git(
            cx,
            &cx.home.join(CHECKOUT),
            &[
                "bundle",
                "create",
                path.to_str().ok_or(CONFLICT)?,
                "HEAD",
                "refs/heads/main",
                "--tags",
            ],
        )?;
        let digest = hash(fs::read(&path).map_err(err)?);
        sync_staged(&path)?;
        fs::rename(path, cx.root.join("previous.bundle")).map_err(err)?;
        Some(digest)
    } else {
        None
    };
    let trial = Cli { cx, home: dir.path() };
    fs::create_dir(dir.path().join(".codex")).map_err(err)?;
    trial.add(&previous.market, bundle.as_deref())?;
    if trial.install(&previous.market)?.registration["market"] != serde_json::to_value(&previous.market).map_err(err)? {
        return Err(CONFLICT.into());
    }
    let selected = trial.switch(&previous.market, &next, None)?;
    trial.switch(&next, &previous.market, bundle.as_deref())?;
    serde_json::to_value(Recovery {
        target: serde_json::from_value(selected.registration).map_err(err)?,
        bundle,
    })
    .map_err(err)
}

pub(super) fn install(cx: &Context, tx: &Transaction) -> Result<Installation, String> {
    let previous: Registration = serde_json::from_value(tx.old.registration.clone()).map_err(err)?;
    let plan: Recovery = serde_json::from_value(tx.data.clone()).map_err(err)?;
    if let Some(digest) = &plan.bundle {
        verified_bundle(cx, digest)?;
    }
    if inspect(cx)? != tx.old
        || plan.target.directory != identity(&tx.target)?
        || plan.target.market != Market::local(cx, &tx.target)?
    {
        return Err(CONFLICT.into());
    }
    let installed = Cli::user(cx).switch(&previous.market, &plan.target.market, None)?;
    if installed.registration != serde_json::to_value(plan.target).map_err(err)? {
        return Err(CONFLICT.into());
    }
    Ok(installed)
}

pub(super) fn restore(cx: &Context, tx: &Transaction) -> Result<Installation, String> {
    let previous: Registration = serde_json::from_value(tx.old.registration.clone()).map_err(err)?;
    let plan: Recovery = serde_json::from_value(tx.data.clone()).map_err(err)?;
    let cli = Cli::user(cx);
    match &previous.market.source {
        Source::Managed { root, .. } => {
            if identity(root)? != previous.directory || Market::local(cx, root)? != previous.market {
                return Err(CONFLICT.into());
            }
        }
        Source::Official { .. } => {
            verified_bundle(cx, plan.bundle.as_deref().ok_or(CONFLICT)?)?;
        }
    }
    let current = cli.registered()?;
    let receipt = cx.root.join("recovered.json");
    let proof = |copy: &Installation| serde_json::to_vec(&(tx, copy)).map(hash).map_err(err);
    if current.as_ref() == Some(&previous.market) {
        if let Ok(installed) = cli.inspect() {
            if installed == tx.old || read_json(&receipt).ok() == Some(json!(proof(&installed)?)) {
                return Ok(installed);
            }
            return Err(CONFLICT.into());
        }
    }
    if current.as_ref() == Some(&plan.target.market) && identity(&tx.target)? != plan.target.directory {
        return Err(CONFLICT.into());
    }
    if tx.old.runtime.try_exists().map_err(err)?
        && tree_digest(&tx.old.runtime)? == tx.old.digest
        && identity(&tx.old.runtime)? != tx.old.directory
    {
        return Err(CONFLICT.into());
    }
    let restored = cli.switch(&plan.target.market, &previous.market, plan.bundle.as_deref())?;
    if restored.registration["cli"] != previous.cli
        || restored.registration["market"] != serde_json::to_value(&previous.market).map_err(err)?
    {
        return Err(CONFLICT.into());
    }
    let mut marker = tempfile::NamedTempFile::new_in(&cx.root).map_err(err)?;
    serde_json::to_writer(&mut marker, &proof(&restored)?).map_err(err)?;
    marker.as_file().sync_all().map_err(err)?;
    marker.persist(receipt).map_err(err)?;
    Ok(restored)
}

pub(super) fn needs_restore(cx: &Context, _tx: &Transaction) -> bool {
    inspect(cx).is_err()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::{interrupt, seed, seed_release};
