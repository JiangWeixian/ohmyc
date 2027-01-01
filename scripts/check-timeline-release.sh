#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
source_package="${1:?Pass an extracted Timeline npm package}"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
umask 077
export TIMELINE_REHEARSAL="$root"
unset TIMELINE_CODEX_SOURCE TIMELINE_LEGACY_DESKTOP
git_source=""
if [[ -n "${3:-}" ]]; then
  export TIMELINE_CODEX_SOURCE="$(cd "$3" && pwd -P)"
  git_source="$TIMELINE_CODEX_SOURCE"
fi
if [[ -n "${2:-}" ]]; then
  mkdir "$root/legacy"
  git -C "$2" archive 6c14f2ddc8ebea910311d4fc260f1ba810df121a:plugins/timeline | tar -xf - -C "$root/legacy"
  export TIMELINE_LEGACY_DESKTOP="$root/legacy"
fi
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD TAURI_SIGNING_PRIVATE_KEY_PATH
pnpm --filter @ohmyc/desktop exec tauri signer generate --ci -p '' -w "$root/test.key" >/dev/null
for channel in stable canary; do
  app=0.1.0
  if [[ "$channel" == canary ]]; then app=0.1.0-canary.1; fi
  node scripts/timeline-release.mjs prepare "$source_package" "$root/$channel" "$app" "$channel" "$git_source"
  pnpm --filter @ohmyc/desktop exec tauri signer sign -f "$root/test.key" -p '' "$root/$channel/timeline.json" >/dev/null
done
rustup show active-toolchain
cargo test -p ohmyc-desktop --lib timeline::release::tests -- --include-ignored --nocapture
