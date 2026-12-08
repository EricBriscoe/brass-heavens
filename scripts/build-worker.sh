#!/usr/bin/env bash
# wrangler's build command: compiles the Rust Worker (crates/worker) to crates/worker/build.
# With WORKER_PREBUILT=1 it keeps the build that is already there: CI builds the Worker once, and
# its test and deploy jobs, which have no Rust toolchain, run and upload those very files.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ "${WORKER_PREBUILT:-}" = 1 ]; then
  [ -f crates/worker/build/index.js ] || { echo "WORKER_PREBUILT=1 but crates/worker/build/index.js is missing" >&2; exit 1; }
  exit 0
fi
exec worker-build --release crates/worker
