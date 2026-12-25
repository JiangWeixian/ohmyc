#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."
cargo test --locked -p ohmyc-core --lib settings::verify_global_keys:: -- --nocapture --test-threads=1
