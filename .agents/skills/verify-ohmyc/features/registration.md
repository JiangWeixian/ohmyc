# Plugin registration

Users can install the timeline plugin alongside unrelated plugins, check its health and remove it while retaining their history. Damaged registries must survive a failed install unchanged.

## Sub-features

- `registration-install` preserves existing entries and metadata.
- `registration-diagnostics` checks the installed plugin and database.
- `registration-uninstall` preserves other plugins and timeline data.
- `registration-reject` refuses invalid JSON without replacing it.

## How to get to it (user POV)

- Run `ohmyc dashboard --install` with an existing registry or one that cannot be parsed.
- Run `ohmyc dashboard --doctor` to inspect the installation.
- Run `ohmyc dashboard --uninstall` to remove the registration.

## Driving it with dashboard.py

Preconditions:

- Run `.agents/skills/verify-ohmyc/dashboard.py all`. Require `jq`, the built plugin, a fresh home with zero transcripts and a UTF-8 BOM registry with an unrelated user plugin, version 2 and extra metadata.

- **Install.** Run `ohmyc dashboard --install`. Expect exit 0 and one `ohmyc-timeline` record with user scope, the bundled directory and the version from its `.claude-plugin/plugin.json`. Compare `before.json` and `installed.json` for unrelated changes.
- **Bundled hooks.** Run `dashboard.py package` to check the pinned version against the installed package and host manifests. Verify the Claude and Codex submit and stop commands and the Antigravity completion hook in the archive. The check reads hook metadata without running any host.
- **Diagnose.** Run `ohmyc dashboard --doctor`. Require exit 0 and `All checks passed` in `diagnostics.json`. Check the separate [sync](sync.md) results before removal.
- **Reinstall.** Repeat `ohmyc dashboard --install` and check `reinstall.json` for `Database already has 0 sessions`. A second initial backfill fails this step.
- **Remove.** Run `ohmyc dashboard --uninstall`. Expect exit 0, `removed.json` matching the original JSON values and `uninstall-db.json` matching the empty store and sync time in `replay-db.json`.
- **Reject corruption.** Run `ohmyc dashboard --install` with the truncated registry. Expect exit 1 and `Invalid plugin registry` in `reject.json`. Compare `broken-before.txt` and `broken-after.txt` byte for byte.

## Gotchas

- The malformed fixture must exist before install. A missing registry would exercise creation instead.
- Missing `jq` or unresolved plugin assets fail this journey. Never substitute personal plugin files.
