#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

current="$(mktemp "${TMPDIR:-/tmp}/ohmyc-core-public-api.XXXXXX")"
trap 'rm -f "$current"' EXIT

cargo public-api -p ohmyc-core --simplified > "$current"
diff -u crates/ohmyc-core/public-api.txt "$current"
echo "public API unchanged"
