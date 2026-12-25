#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
version=1.7.4
digest=936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88
jar="${TLA2TOOLS:-${XDG_CACHE_HOME:-$HOME/.cache}/formal-verify/tla2tools-$version.jar}"
if [[ ! -f "$jar" ]]; then
  mkdir -p "$(dirname "$jar")"
  curl -fsSL --retry 3 "https://github.com/tlaplus/tlaplus/releases/download/v$version/tla2tools.jar" -o "$work/tla2tools.jar"
  echo "$digest  $work/tla2tools.jar" | shasum -a 256 -c -
  mv "$work/tla2tools.jar" "$jar"
fi
echo "$digest  $jar" | shasum -a 256 -c -
for model in AssistantSnapshots AssistantReceipts; do
  echo "Checking $model"
  cp "verification/assistant/$model".{tla,cfg} "$work/"
  java -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers 1 -metadir "$work/$model-states" \
    -config "$work/$model.cfg" "$work/$model.tla"
done
