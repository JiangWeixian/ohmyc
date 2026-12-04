#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

out="$root/packages/shared/src/generated"
rm -rf "$out"
mkdir -p "$out"
export TS_RS_EXPORT_DIR="$out"

cargo test --all-features export_bindings

find "$out" -type f -name '*.ts' -exec perl -pi -e 's/[ \t]+$//' {} +

if grep -R -n "bigint" "$out"; then
  echo "generated IPC types must not contain bigint; use #[ts(type = \"number\")] on 64-bit wire fields" >&2
  exit 1
fi

files=()
while IFS= read -r file; do
  files+=("$file")
done < <(find "$out" -type f -name '*.ts' | LC_ALL=C sort)
{
  for file in "${files[@]}"; do
    name="${file#"$out"/}"
    printf "export * from './%s'\n" "${name%.ts}"
  done
} > "$out/index.ts"
