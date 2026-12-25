# Timeline sync

A user imports an existing coding session on first install, adds a turn to the same transcript and synchronizes twice to check that history stays accurate.

## Sub-features

- `sync-install` imports a transcript into an empty database.
- `sync-growth` indexes an appended turn containing multibyte characters.
- `sync-replay` skips an unchanged transcript.

## How to get to it (user POV)

- Run `ohmyc dashboard --install` with existing session history.
- Run `ohmyc dashboard --sync` after continuing the session and again without further edits.
- Inspect `ohmyc dashboard --doctor` after sync.

## Driving it with dashboard.py

Preconditions:

- Run `.cursor/skills/verify-ohmyc/dashboard.py all`. Require one synthetic transcript named `abc.jsonl` and no database before the install step.

- **Import.** Run `ohmyc dashboard --install`. Require one indexed file, zero errors and one session `abc` with one turn in `install-db.json`.
- **Continue.** Append the second turn `你好` and run `ohmyc dashboard --sync`. Require one indexed file and one session with two turns in `sync-db.json`. Compare `last_offset` with the byte length of `input-1.jsonl`.
- **Repeat.** Run `ohmyc dashboard --sync` unchanged. Require `0 indexed, 1 skipped, 0 errors` in `replay.json`. The session, including `ingested_at` and offset, must match the preceding snapshot.
- **Inspect.** Run `ohmyc dashboard --doctor`. Require `Sessions: 1` in `after-sync.json`. Both diagnostics must show a sync time. Fail on `Last sync: never`.
- **Proof.** Check both `input-*.jsonl` files, command logs and `*-db.json` snapshots. Require `integrity` equal to `ok`. For install, sync and replay, require `last_sync_at` within the corresponding command’s start and finish times.

## Gotchas

- Use UTF-8 bytes including the newline for offsets. Character counts will be wrong.
- A successful import can coexist with an incorrect last sync display. Check the stored time independently of the displayed value.
- Missing transcript data invalidates this journey even when the CLI exits successfully.
