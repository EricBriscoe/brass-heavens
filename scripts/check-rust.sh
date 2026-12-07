#!/usr/bin/env bash
# Everything CI's rust job checks, failing on the first problem: fmt, clippy (native and wasm), tests.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all --check
cargo clippy --workspace --all-targets --quiet -- -D warnings
cargo clippy -p brass-game -p brass-admin -p brass-worker --target wasm32-unknown-unknown --quiet -- -D warnings
cargo test --workspace --quiet 2>&1 | grep -E "^test result|FAILED|panicked|error" | grep -v "ok. 0 passed" || true
cargo test --workspace --quiet > /dev/null 2>&1
echo "rust checks passed"
