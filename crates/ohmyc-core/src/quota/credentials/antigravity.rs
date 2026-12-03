use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

use super::{env_path, find_on_path, home_join, run_with_timeout};

// ---------------------------------------------------------------------------
// Antigravity CLI (`agy`)
//
// No credential files are read. The official CLI owns authentication and the
// quota request. An explicit path is authoritative; automatic discovery uses
// PATH and the standard per-user/Homebrew locations.
// ---------------------------------------------------------------------------

pub fn antigravity_cli() -> Option<PathBuf> {
    if let Some(path) = env_path("ANTIGRAVITY_CLI_PATH") {
        return executable_file(&path).then_some(path);
    }
    find_on_path(&["agy"]).or_else(|| {
        [
            home_join(".local/bin/agy"),
            Some(PathBuf::from("/opt/homebrew/bin/agy")),
            Some(PathBuf::from("/usr/local/bin/agy")),
        ]
        .into_iter()
        .flatten()
        .find(|path| executable_file(path))
    })
}

fn executable_file(path: &std::path::Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub fn run_antigravity_cli(binary: &std::path::Path, args: &[&str], timeout: Duration) -> Option<Output> {
    let working = tempfile::tempdir().ok()?;
    let mut command = Command::new(binary);
    command
        .args(args)
        .current_dir(working.path())
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true")
        .env("BROWSER", "ohmyc-disabled-browser");
    run_with_timeout(command, timeout)
}
