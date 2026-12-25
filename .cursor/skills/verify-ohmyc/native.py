#!/usr/bin/env python3
"""Drive a private macOS Tauri debug process using the built desktop frontend."""
import argparse
from contextlib import closing, ExitStack
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import queue
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
DIST = ROOT / 'packages/desktop/dist'
APP = ROOT / 'target/debug/ohmyc-desktop'
CLI = ROOT / 'packages/cli/dist/index.mjs'


def seed(home, env, proof):
    session = str(uuid.uuid4())
    transcript = home / f'claude/projects/demo/{session}.jsonl'
    transcript.parent.mkdir(parents=True)
    transcript.write_text('{"type":"user","timestamp":"2026-01-02T00:00:00Z","message":{"role":"user","content":"hello"}}\n')
    with (proof / 'install.log').open('w') as log:
        subprocess.run(['node', CLI, 'dashboard', '--install'], env=env, cwd=home,
                       check=True, stdout=log, stderr=subprocess.STDOUT, timeout=30)
    with closing(sqlite3.connect((home / 'store/timeline.db').as_uri() + '?mode=ro', uri=True)) as db:
        sync = int(db.execute("SELECT value FROM meta WHERE key='last_sync_at'").fetchone()[0])

    # A minimal local T3 v2 projection, read by the real five-second watcher.
    path = home / 't3/userdata/statev2.sqlite'
    path.parent.mkdir(parents=True)
    with closing(sqlite3.connect(path)) as db:
        db.executescript("""
          CREATE TABLE projection_projects(project_id,title,deleted_at,archived_at);
          CREATE TABLE orchestration_v2_projection_threads(thread_id,project_id,title,payload_json,deleted_at,archived_at);
          CREATE TABLE orchestration_v2_projection_runs(thread_id,run_id,ordinal,status,requested_at,completed_at);
          CREATE TABLE orchestration_v2_projection_messages(thread_id,run_id,role,streaming,created_at,payload_json);
          CREATE TABLE orchestration_v2_projection_runtime_requests(thread_id,status,kind);
          INSERT INTO projection_projects VALUES(1,'Scratch',NULL,NULL);
          INSERT INTO orchestration_v2_projection_threads VALUES
            ('003a4d31-465d-40dc-bdb8-014172ccccca',1,'Native verification thread','{}',NULL,NULL);
          INSERT INTO orchestration_v2_projection_runs
            SELECT thread_id,'run',1,'running',strftime('%Y-%m-%dT%H:%M:%fZ','now'),NULL
            FROM orchestration_v2_projection_threads;
        """)
    return sync, session


class IPv6Server(ThreadingHTTPServer):
    address_family = socket.AF_INET6


def serve(stack, events, done, session):
    html = (DIST / 'index.html').read_text()
    driver = Path(__file__).with_name('native.js').read_text()
    page = html.replace('</body>', f'<script type="module" data-session="{session}">{driver}</script></body>').encode()

    class Handler(SimpleHTTPRequestHandler):
        def __init__(self, *args):
            super().__init__(*args, directory=str(DIST))

        def log_message(self, *args):
            pass

        def send(self, data, mime):
            self.send_response(200)
            self.send_header('Content-Type', mime)
            self.send_header('Cache-Control', 'no-store')
            self.send_header('Content-Length', str(len(data)))
            self.send_header('Content-Security-Policy', "default-src 'self' data: blob: 'unsafe-inline'")
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            if self.path in ('/', '/index.html'):
                self.send(page, 'text/html; charset=utf-8')
            else:
                super().do_GET()

        def do_POST(self):
            size = int(self.headers.get('Content-Length', 0))
            if (self.path != '/__proof' or not 0 < size <= 2048
                    or self.headers.get('Origin') != 'http://localhost:1420'):
                return self.send_error(403)
            event = json.loads(self.rfile.read(size))
            if event['step'] != 'poll':
                events.put(event)
            self.send(json.dumps(done.copy()).encode(), 'application/json')

    # Own both addresses of the dev URL. An existing server must never receive a webview.
    for server_type, host in [(ThreadingHTTPServer, '127.0.0.1'), (IPv6Server, '::1')]:
        server = stack.enter_context(server_type((host, 1420), Handler))
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        stack.callback(server.shutdown)


def stop(process):
    if process.poll() is None:
        os.killpg(process.pid, signal.SIGTERM)
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()


def build_probe(home):
    # WindowServer layer and ID only. Do not request screenshots or window titles.
    probe = home / 'windows'
    subprocess.run(['swiftc', '-o', probe, '-'], check=True, text=True, timeout=120, input='''
import AppKit
let rows = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as! [[String: Any]]
for row in rows where row["kCGWindowOwnerPID"] as? Int == Int(CommandLine.arguments[1]) {
    if row["kCGWindowLayer"] as? Int == NSWindow.Level.floating.rawValue {
        print(row["kCGWindowNumber"] as! Int)
    }
}
''')
    def windows(pid):
        result = subprocess.check_output([probe, str(pid)], timeout=5, text=True)
        return set(map(int, result.split()))
    return windows


def verify(home, proof, mode):
    store = home / 'store'
    env = dict(HOME=str(home), CFFIXED_USER_HOME=str(home), PATH=os.environ['PATH'],
               OHMYC_HOME=str(store), OHMYC_QUOTA_ENABLED='false', OHMYC_LOG_CONSOLE='true',
               AGENT_HOME=str(home / 'claude'), CLAUDE_CONFIG_DIR=str(home / 'claude'),
               OHMYC_CLAUDE_HOME=str(home / 'claude'), T3CODE_HOME=str(home / 't3'))
    floating_windows = build_probe(home)
    sync, session = seed(home, env, proof)
    events, done = queue.Queue(), []
    with ExitStack() as stack:
        serve(stack, events, done, session)
        output = stack.enter_context((proof / 'desktop.log').open('w'))
        process = subprocess.Popen([APP], cwd=home, env=env, start_new_session=True,
                                   stdout=output, stderr=subprocess.STDOUT)
        stack.callback(stop, process)
        head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
        (proof / 'run.json').write_text(json.dumps(dict(pid=process.pid, head=head, mode=mode,
                                                       scratch=str(home), sync=sync, session=session), indent=2))
        trace = stack.enter_context((proof / 'events.jsonl').open('w', buffering=1))
        baseline = set()
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            if process.poll() is not None:
                raise RuntimeError(f'Desktop exited early ({process.returncode}), see desktop.log')
            try:
                event = events.get(timeout=0.2)
            except queue.Empty:
                continue
            step = event['step']
            print(step, flush=True)
            event['time'] = time.time()
            print(json.dumps(event), file=trace)
            if step == 'failure':
                raise RuntimeError(event['error'])
            if step == 'timeline':
                if event.get('sync') != sync or event.get('sessions') != 1:
                    raise RuntimeError('CLI database and native timeline_status disagree')
                baseline = floating_windows(process.pid)
                print('PASS doctor', flush=True)
                if mode == 'doctor':
                    return
                done.append('checked')
            if step == 'composition-shown':
                with closing(sqlite3.connect(home / 't3/userdata/statev2.sqlite')) as db:
                    db.execute("UPDATE orchestration_v2_projection_threads SET title='Updated verification thread'")
                    db.execute("""INSERT INTO orchestration_v2_projection_runs
                        SELECT thread_id,'next',2,'running',strftime('%Y-%m-%dT%H:%M:%fZ','now'),NULL
                        FROM orchestration_v2_projection_threads""")
                    db.commit()
            if step in ('first-panel', 'second-panel', 'disabled', 'final-off', 'keycaps'):
                active = step not in ('disabled', 'final-off')
                settings = json.loads((store / 'settings.json').read_text())['assistant']
                sock = store / 'assistant-events.sock'
                print(json.dumps(dict(step=step, settings=settings, socket=sock.is_socket())), file=trace)
                if settings['enabled'] != active or settings.get('globalKeys') or sock.is_socket() != active:
                    raise RuntimeError('Assistant settings or socket do not match the switch')
                if step == 'keycaps' and settings.get('keyDisplay') != 'keycaps':
                    raise RuntimeError('Keycaps selection did not persist')
                if step != 'keycaps':
                    until = time.monotonic() + 4
                    while True:
                        windows = floating_windows(process.pid) - baseline
                        if len(windows) == int(active) or time.monotonic() > until:
                            break
                        time.sleep(0.1)
                    print(json.dumps(dict(step=step, floating=sorted(windows))), file=trace)
                    if len(windows) != int(active):
                        raise RuntimeError(f'Unexpected floating windows at {step}: {windows}')
                if not active:
                    done.append('closed' if step == 'disabled' else 'closed-again')
            if step == 'responsive':
                required = {'open-main', 'checked', 'enabled', 'first-panel', 'keycaps',
                            'physical-preview', 'composition-sent', 'composition-shown', 'thread-updated',
                            'closed', 'reopened', 'second-panel', 'closed-again'}
                if not required.issubset(done) or event.get('sessions') != 1:
                    raise RuntimeError('Incomplete panel lifecycle')
                print('PASS native panel, T3 Code fixture, IME commit and reopen')
                return
            done.append(step)
        raise RuntimeError(f'Native timeout after {done}, see desktop.log')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=['doctor', 'all'])
    args = parser.parse_args()
    if sys.platform != 'darwin':
        parser.error('Requires a macOS desktop session')
    proof = Path(tempfile.mkdtemp(prefix='ohmyc-native-proof-'))
    print('Evidence:', proof, flush=True)
    # macOS Unix-domain socket paths must fit in 104 bytes.
    with tempfile.TemporaryDirectory(dir='/tmp', prefix='ohmyc-native-') as scratch:
        verify(Path(scratch).resolve(), proof, args.mode)
