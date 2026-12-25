#!/usr/bin/env python3
"""Drive the built dashboard CLI without inheriting a user's data paths."""
import argparse
import json
import os
from pathlib import Path
import pty
import shutil
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing

ROOT = Path(__file__).resolve().parents[3]
CLI = ROOT / "packages/cli/dist/index.mjs"


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def verify(home, proof, mode):
    agent = home / "claude"
    store = home / "ohmyc"
    registry = agent / "plugins/installed_plugins.json"
    transcript = agent / "projects/project/abc.jsonl"
    db = store / "timeline.db"
    env = dict(PATH=os.environ["PATH"], HOME=str(home), OHMYC_HOME=str(store),
               AGENT_HOME=str(agent), CLAUDE_CONFIG_DIR=str(agent), OHMYC_LOG_CONSOLE="true")

    def save(name, data):
        (proof / f"{name}.json").write_text(json.dumps(data, indent=2) + "\n")

    def command(step, *args, expected=0, contains=None):
        argv = ["node", str(CLI), *args]
        started = time.time_ns() // 1_000_000
        master, slave = pty.openpty()
        try:
            result = subprocess.run(argv, env=env, cwd=home, stdin=slave, capture_output=True,
                                    encoding="utf-8", start_new_session=True, timeout=30)
        finally:
            os.close(master)
            os.close(slave)
        save(step, dict(argv=argv, stdout=result.stdout, stderr=result.stderr, exit=result.returncode,
                        started=started, finished=time.time_ns() // 1_000_000))
        check(result.returncode == expected, f"Unexpected exit {result.returncode}, see {step}.json")
        if contains:
            check(contains in result.stdout + result.stderr, f"Expected {contains!r}, see {step}.json")
        return result.stdout

    def snapshot(step, turns):
        with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
            conn.row_factory = sqlite3.Row
            integrity = conn.execute("PRAGMA integrity_check").fetchone()[0]
            sync = conn.execute("SELECT value FROM meta WHERE key='last_sync_at'").fetchone()
            last_sync = int(sync[0]) if sync else None
            rows = [dict(row) for row in conn.execute(
                "SELECT session_id, turns, last_offset, ingested_at FROM sessions")]
        size = transcript.stat().st_size
        save(step + "-db", dict(integrity=integrity, transcript_bytes=size, sessions=rows, last_sync_at=last_sync))
        if step != "uninstall":
            run = json.loads((proof / f"{step}.json").read_text())
            check(last_sync and run["started"] <= last_sync <= run["finished"], f"{step}: stale or missing sync time")
        check(integrity == "ok" and len(rows) == 1, f"{step}: expected one healthy session")
        row = rows[0]
        check((row["session_id"], row["turns"], row["last_offset"]) == ("abc", turns, size),
              f"{step}: wrong session, turn count or byte offset")
        return row

    def append(second, content):
        message = dict(type="user", timestamp=f"2026-01-02T00:00:0{second}Z",
                       message=dict(role="user", content=content))
        with transcript.open("a", encoding="utf-8") as stream:
            stream.write(json.dumps(message, ensure_ascii=False) + "\n")
        shutil.copyfile(transcript, proof / f"input-{second}.jsonl")

    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    save("run", dict(mode=mode, head=head, scratch=str(home), jq=shutil.which("jq")))
    check(CLI.is_file(), "Build @ohmyc/cli and its dependencies first")
    check(shutil.which("jq"), "Install jq before running the dashboard journey")
    version = json.loads((CLI.parents[1] / "package.json").read_text())["version"]
    check(command("version", "--version").startswith(f"ohmyc/{version} "), "Wrong CLI version")
    help_text = command("help", "dashboard", "--help")
    for flag in ("--install", "--uninstall", "--sync", "--doctor"):
        check(flag in help_text, f"Missing dashboard flag {flag}")
    check(not any(home.iterdir()), "Version or help wrote to the empty home")
    print("PASS doctor")
    if mode == "doctor":
        return

    registry.parent.mkdir(parents=True)
    original = dict(version=2, plugins={"other@market": [dict(scope="user")]}, extra=True)
    registry.write_text(json.dumps(original), encoding="utf-8-sig")
    shutil.copyfile(registry, proof / "before.json")
    transcript.parent.mkdir(parents=True)
    append(0, "hello")
    command("install", "dashboard", "--install", contains="1 indexed, 0 skipped, 0 errors")
    shutil.copyfile(registry, proof / "installed.json")
    installed = json.loads(registry.read_text(encoding="utf-8-sig"))
    plugin, = installed["plugins"].pop("ohmyc-timeline")
    check(installed == original and plugin["scope"] == "user" and Path(plugin["installPath"]).is_dir(),
          "Unexpected plugin registration or unrelated registry changes")
    snapshot("install", 1)
    diagnostics = command("diagnostics", "dashboard", "--doctor", contains="All checks passed")
    check("Last sync: " in diagnostics and "Last sync: never" not in diagnostics, "Missing initial sync time")
    command("reinstall", "dashboard", "--install", contains="Database already has 1 sessions")

    append(1, "你好")
    command("sync", "dashboard", "--sync", contains="1 indexed, 0 skipped, 0 errors")
    updated = snapshot("sync", 2)
    command("replay", "dashboard", "--sync", contains="0 indexed, 1 skipped, 0 errors")
    check(snapshot("replay", 2) == updated, "Unchanged session was rewritten")
    status = command("after-sync", "dashboard", "--doctor", contains="Sessions: 1")
    check("Last sync: " in status and "Last sync: never" not in status, "Missing sync time")
    print("PASS sync")

    command("uninstall", "dashboard", "--uninstall")
    shutil.copyfile(registry, proof / "removed.json")
    check(json.loads(registry.read_text(encoding="utf-8-sig")) == original, "Registry not restored")
    check(snapshot("uninstall", 2) == updated, "Uninstall changed the session")
    registry.write_bytes(b'{"plugins":')
    shutil.copyfile(registry, proof / "broken-before.txt")
    command("reject", "dashboard", "--install", expected=1, contains="Invalid plugin registry")
    shutil.copyfile(registry, proof / "broken-after.txt")
    check(registry.read_bytes() == (proof / "broken-before.txt").read_bytes(), "Damaged file overwritten")
    print("PASS registration")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["doctor", "all"])
    args = parser.parse_args()
    proof = Path(tempfile.mkdtemp(prefix="ohmyc-cli-proof-"))
    print("Evidence:", proof, flush=True)
    with tempfile.TemporaryDirectory(prefix="ohmyc-cli-home-") as home:
        verify(Path(home), proof, args.mode)
