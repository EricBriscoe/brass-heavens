#!/usr/bin/env bash
# Builds the Rust/WASM game and admin dashboard into one static site:
#   <out>/          the game (crates/game) plus public/ (fonts, icon, manifest, service worker, headers)
#   <out>/admin/    the playtest review dashboard (crates/admin)
set -euo pipefail
out="${1:-dist}"
root="$(cd "$(dirname "$0")/.." && pwd)"
case "$out" in /*) ;; *) out="$root/$out" ;; esac
rm -rf "$out"
# The dashboard builds beside the game. cargo locks a target directory for the length of a build,
# so it has one of its own (target/admin).
(cd "$root/crates/admin" && CARGO_TARGET_DIR="$root/target/admin" trunk build --release --public-url /admin/ --dist "$root/target/admin/dist") &
admin=$!
trap 'kill "$admin" 2>/dev/null || true' EXIT
# The game's two programs compile side by side in one cargo run; Trunk, which builds them one after
# the other, then finds both built.
(cd "$root/crates/game" && cargo build --release --target wasm32-unknown-unknown --bins && trunk build --release --dist "$out")
wait "$admin"
mv "$root/target/admin/dist" "$out/admin"
cp -R "$root/public/." "$out/"
for f in "$out"/*.wasm "$out"/admin/*.wasm; do
  printf '%s: %s bytes gzipped\n' "${f#"$out"/}" "$(gzip -9c "$f" | wc -c | tr -d ' ')"
done
