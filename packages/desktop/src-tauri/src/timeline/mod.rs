use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

mod wire;
pub use wire::*;
mod antigravity;
mod codex;
pub mod manager;
mod opencode;
mod release;

#[cfg(target_os = "macos")]
pub(crate) use manager::clear_activity;
#[cfg(unix)]
pub(crate) use manager::observe;
pub use manager::schedule;
use release::Release;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum TimelineHost {
    Codex,
    Opencode,
    Antigravity,
}

impl TimelineHost {
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Opencode => "opencode",
            Self::Antigravity => "antigravity",
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct Installation {
    runtime: PathBuf,
    source: String,
    registration: Value,
    version: String,
    build_id: Option<String>,
    digest: String,
    directory: String,
    installation_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Transaction {
    old: Installation,
    target: PathBuf,
    data: Value,
}

struct Context {
    home: PathBuf,
    root: PathBuf,
    host: TimelineHost,
    release: Release,
    authority: Option<String>,
    #[cfg(test)]
    isolated: bool,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn hash(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(bytes))
}

// Host commands run while the installation lock is held. A stalled CLI must
// release it so that a queued stop or recovery can proceed.
fn output(cmd: Command) -> Result<std::process::Output, String> {
    output_with_timeout(cmd, std::time::Duration::from_secs(20))
}

fn output_with_timeout(cmd: Command, limit: std::time::Duration) -> Result<std::process::Output, String> {
    tauri::async_runtime::block_on(async move {
        let mut child = tokio::process::Command::from(cmd);
        child.kill_on_drop(true);
        tokio::time::timeout(limit, child.output())
            .await
            .map_err(|_| "The host command timed out. Check the CLI and retry.".to_string())?
            .map_err(err)
    })
}

fn read_json(path: &Path) -> Result<Value, String> {
    serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)
}

fn physical_id(path: &Path) -> Result<(String, String), String> {
    let meta = path.symlink_metadata().map_err(err)?;
    if meta.is_symlink() || (!meta.is_dir() && !meta.is_file()) {
        return Err("Linked or special files stay manual.".into());
    }
    #[cfg(unix)]
    let file = {
        use std::os::unix::fs::MetadataExt;
        format!("{}\n{}", meta.dev(), meta.ino())
    };
    #[cfg(windows)]
    let file = {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows_sys::Win32::Storage::FileSystem::*;
        let handle = fs::File::options()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .map_err(err)?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        if unsafe { GetFileInformationByHandle(handle.as_raw_handle(), &mut info) } == 0 {
            return Err(err(std::io::Error::last_os_error()));
        }
        format!(
            "{}\n{}",
            info.dwVolumeSerialNumber,
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)
        )
    };
    let created = meta
        .created()
        .map_err(err)?
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(err)?
        .as_nanos();
    Ok((file, created.to_string()))
}

fn identity(path: &Path) -> Result<String, String> {
    let (file, created) = physical_id(path)?;
    let canonical = dunce::canonicalize(path).map_err(err)?;
    if canonical != path {
        return Err("Linked paths stay manual.".into());
    }
    Ok(hash(format!("{}\n{file}\n{created}", canonical.display())))
}

fn installation(runtime: &Path, source: String, registration: Value) -> Result<Installation, String> {
    let directory = identity(runtime)?;
    let digest = tree_digest(runtime)?;
    let package = read_json(&runtime.join("package.json"))?;
    if package["name"] != "@ohmyc/timeline-plugin" {
        return Err("Unknown Timeline package.".into());
    }
    let version = package["version"]
        .as_str()
        .ok_or("Missing Timeline version.")?
        .to_owned();
    let marker = runtime.join(".ohmyc-build.json");
    let build_id = if marker.try_exists().map_err(err)? {
        Some(
            read_json(&marker)?["buildId"]
                .as_str()
                .ok_or("Invalid build identifier.")?
                .to_owned(),
        )
    } else {
        None
    };
    let installation_id = hash(format!(
        "{}\n{}",
        dunce::canonicalize(runtime).map_err(err)?.display(),
        physical_id(runtime)?.0
    ));
    Ok(Installation {
        runtime: runtime.to_owned(),
        source,
        registration,
        version,
        build_id,
        digest,
        directory,
        installation_id,
    })
}

fn tree_digest(path: &Path) -> Result<String, String> {
    fn walk(root: &Path, path: &Path, files: &mut Vec<(String, bool, String)>, total: &mut u64) -> Result<(), String> {
        if !path.symlink_metadata().map_err(err)?.is_dir() {
            return Err("Timeline must be a local directory.".into());
        }
        for entry in fs::read_dir(path).map_err(err)? {
            let p = entry.map_err(err)?.path();
            let meta = p.symlink_metadata().map_err(err)?;
            if meta.is_dir() {
                walk(root, &p, files, total)?;
            } else if meta.is_file() {
                *total = total.saturating_add(meta.len());
                if *total > 64 * 1024 * 1024 || files.len() >= 4096 {
                    return Err("Unexpected Timeline package size.".into());
                }
                let name = p
                    .strip_prefix(root)
                    .map_err(err)?
                    .to_str()
                    .ok_or("Unsupported filename.")?
                    .replace(std::path::MAIN_SEPARATOR, "/");
                #[cfg(unix)]
                let executable = {
                    use std::os::unix::fs::PermissionsExt;
                    meta.permissions().mode() & 0o111 != 0
                };
                #[cfg(not(unix))]
                let executable = false;
                files.push((name, executable, hash(fs::read(p).map_err(err)?)));
            } else {
                return Err("Linked or special files stay manual.".into());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(path, path, &mut files, &mut 0)?;
    files.sort();
    Ok(hash(serde_json::to_vec(&files).map_err(err)?))
}

impl Context {
    #[cfg(test)]
    fn test(home: &Path, host: TimelineHost, target: &Path) -> Self {
        let home = home.canonicalize().unwrap();
        let root = home.join(".ohmyc/test-updates").join(host.name());
        fs::create_dir_all(&root).unwrap();
        Self {
            home,
            root,
            host,
            release: Release::test(target),
            authority: None,
            isolated: true,
        }
    }

    fn command(&self, program: &str) -> Result<Command, String> {
        let mut paths = vec![
            self.home.join(".local/bin"),
            self.home.join(".opencode/bin"),
            self.home.join(".codex/packages/standalone/current/bin"),
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
        ];
        if let Some(path) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&path).filter(|p| p.is_absolute()));
        }
        #[cfg(windows)]
        let suffixes = if matches!(program, "codex" | "opencode") {
            &[".exe", ".cmd"][..]
        } else {
            &[".exe"][..]
        };
        #[cfg(not(windows))]
        let suffixes = &[""];
        let exe = paths
            .iter()
            .flat_map(|p| suffixes.iter().map(move |ext| p.join(format!("{program}{ext}"))))
            .find(|p| p.is_file())
            .ok_or_else(|| format!("Could not find the {program} command."))?;
        let mut cmd = Command::new(exe);
        cmd.current_dir(&self.home)
            .env_clear()
            .env("HOME", &self.home)
            .env("PATH", std::env::join_paths(paths).map_err(err)?)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::null());
        #[cfg(windows)]
        for key in ["SystemRoot", "APPDATA", "LOCALAPPDATA", "USERPROFILE", "TEMP", "TMP"] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        Ok(cmd)
    }

    fn inspect(&self) -> Result<Installation, String> {
        match self.host {
            TimelineHost::Codex => codex::inspect(self),
            TimelineHost::Opencode => opencode::inspect(self),
            TimelineHost::Antigravity => antigravity::inspect(self),
        }
    }
}

// Windows requires write access to flush a staged file to disk.
fn sync_staged(path: &Path) -> Result<(), String> {
    fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.sync_all())
        .map_err(err)
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    for entry in fs::read_dir(src).map_err(err)? {
        let entry = entry.map_err(err)?;
        let out = dst.join(entry.file_name());
        let kind = entry.file_type().map_err(err)?;
        if kind.is_dir() {
            fs::create_dir(&out).map_err(err)?;
            copy_tree(&entry.path(), &out)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &out).map_err(err)?;
            sync_staged(&out)?;
        } else {
            return Err("Unexpected file in staged package.".into());
        }
    }
    Ok(())
}
