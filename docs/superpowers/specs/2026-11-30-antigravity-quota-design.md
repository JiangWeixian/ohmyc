# Antigravity quota design

## Intent

Show Antigravity (`agy`) quota in OhMyC without asking the user to trust an OAuth-token or internal-API integration. The user is specifically concerned about account suspension, so the implementation favors the official CLI over richer but undocumented data sources.

## Decisions

- Run only `agy -p /usage --output-format json` (introduced in `agy` 1.1.11). Never send a model prompt, read OAuth files, call Google Cloud Code endpoints, scrape the TUI, or probe the local language server.
- Resolve the executable with `ANTIGRAVITY_CLI_PATH` first, then `agy` on PATH, then the existing well-known locations (`~/.local/bin/agy`, `/opt/homebrew/bin/agy`, `/usr/local/bin/agy`). An explicit but unusable override is authoritative.
- Every CLI child gets `AGY_CLI_DISABLE_AUTO_UPDATE=true` and a nonfunctional `BROWSER` value. Use a temporary working directory, a 3-second version-check timeout, a 90-second usage timeout, and the existing 64 KiB stdout cap. Never log credentials or raw stderr.
- Require a parseable version of at least 1.1.11. Unknown or older versions are unsupported rather than guessed compatible.
- Parse `command.data.groups[].buckets[]`, accepting camelCase and snake_case field names. Convert `remainingFraction` / `remaining_fraction` to used percent and preserve reset timestamps. Missing fractions remain unknown, never fabricated zero or 100%.
- Map the two account-level families, Gemini and Claude+GPT, to separate 5-hour and weekly `UsageWindow` values. Menubar rows include these families and use compact `G5`/`GW`/`C5`/`CW` tags so they are not confused with model-specific windows from other providers.
- Add `QuotaProvider::Antigravity` to the existing registry and TypeScript contract. It is disabled by default, like Claude's opt-in behavior, and can be enabled with `OHMYC_QUOTA_ANTIGRAVITY_ENABLED` or Settings.
- Coalesce Antigravity fetches for 15 minutes inside the desktop process, including manual refreshes. Cache success and failure snapshots by executable path; other providers keep their existing cadence.
- Mark snapshots `OfficialEndpoint` because the data comes from the official CLI. No identity is inferred from print output.

## Failure behavior

- Missing CLI: `NotLoggedIn` with the `agy` recovery hint.
- Old/unknown version, unsupported payload, or no measured buckets: `Unsupported` or a sanitized `Error`, never fake data.
- Failed CLI invocation or timeout: sanitized `Error`; the existing stale-snapshot merge may retain previous good data.
- If the real executable cannot be located during development, unit tests still prove the contract, but live verification remains explicitly unchecked.

## Verification

Use fixture parsing, a fake CLI that records arguments/environment and invocation count, registry/settings/UI tests, full Rust and TypeScript suites, clippy, Storybook, and production build. Run the real CLI only when its actual path is available and the user has opted in.
