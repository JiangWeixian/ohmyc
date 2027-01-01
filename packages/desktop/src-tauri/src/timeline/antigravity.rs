use super::*;

pub(super) fn inspect(cx: &Context) -> Result<Installation, String> {
    if !cfg!(target_os = "macos") {
        return Err("Antigravity Desktop updates require macOS.".into());
    }
    let runtime = cx.home.join(".gemini/config/plugins/ohmyc-timeline");
    if !runtime.is_dir() {
        return Err("No user-level Antigravity Desktop installation found.".into());
    }
    identity(&runtime)?;
    let mut cmd = cx.command("agy")?;
    cmd.args(["plugin", "list", "--json"]);
    let output = output(cmd)?;
    if !output.status.success() {
        return Err("Antigravity could not list installed plugins.".into());
    }
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).map_err(err)?;
    let matches: Vec<_> = rows
        .iter()
        .filter(|item| {
            item["name"] == "ohmyc-timeline"
                || item["hooks"]
                    .as_array()
                    .is_some_and(|hooks| hooks.iter().any(|h| h == "ohmyc-timeline"))
        })
        .collect();
    let [entry] = matches.as_slice() else {
        return Err("Expected one registered Timeline plugin.".into());
    };
    if entry["enabled"] != true
        || entry["name"] != "ohmyc-timeline"
        || entry["path"] != runtime.to_str().unwrap_or_default()
        || entry["hooks"] != serde_json::json!(["ohmyc-timeline"])
    {
        return Err("Timeline is disabled or registered elsewhere.".into());
    }
    let state = installation(&runtime, "Antigravity user plugins".into(), (*entry).clone())?;
    if entry["version"] != state.version {
        return Err("The registered and installed versions differ.".into());
    }
    Ok(state)
}

pub(super) fn prepare(cx: &Context, old: &Installation, target: &Path) -> Result<Value, String> {
    let stage = tempfile::Builder::new()
        .prefix("swap-")
        .tempdir_in(&cx.root)
        .map_err(err)?;
    copy_tree(&target.join("plugins/timeline"), stage.path())?;
    let id = physical_id(stage.path())?;
    let previous = physical_id(&old.runtime)?;
    if id.0.split_once('\n').map(|p| p.0) != previous.0.split_once('\n').map(|p| p.0)
        || tree_digest(stage.path())? != cx.release.digest
    {
        return Err("Cannot stage Timeline on the same verified volume.".into());
    }
    Ok(serde_json::json!({"backup":stage.keep(),"before":previous,"after":id,"digest":cx.release.digest}))
}

fn exchange(cx: &Context, tx: &Transaction, undo: bool) -> Result<(), String> {
    let backup = Path::new(tx.data["backup"].as_str().ok_or("Missing backup path.")?);
    let live = &tx.old.runtime;
    if backup.parent() != Some(cx.root.as_path()) || live != &cx.home.join(".gemini/config/plugins/ohmyc-timeline") {
        return Err("Unexpected Timeline recovery paths.".into());
    }
    let (before, after) = if undo {
        (backup, live.as_path())
    } else {
        (live.as_path(), backup)
    };
    if tx.data["before"] != serde_json::json!(physical_id(before)?)
        || tx.data["after"] != serde_json::json!(physical_id(after)?)
        || tree_digest(before)? != tx.old.digest
        || tx.data["digest"] != tree_digest(after)?
    {
        return Err("The installation or backup changed. Both copies were preserved.".into());
    }
    cx.guard()?;
    #[cfg(target_os = "macos")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let a = CString::new(live.as_os_str().as_bytes()).map_err(err)?;
        let b = CString::new(backup.as_os_str().as_bytes()).map_err(err)?;
        // Both C strings live through renamex_np. RENAME_SWAP requires two existing paths.
        if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
            return Err(err(std::io::Error::last_os_error()));
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    Err("Antigravity requires macOS.".into())
}

pub(super) fn install(cx: &Context, tx: &Transaction) -> Result<(), String> {
    exchange(cx, tx, false)
}

pub(super) fn restore(cx: &Context, tx: &Transaction) -> Result<(), String> {
    if identity(&tx.old.runtime)? == tx.old.directory && tree_digest(&tx.old.runtime)? == tx.old.digest {
        return Ok(());
    }
    exchange(cx, tx, true)
}
