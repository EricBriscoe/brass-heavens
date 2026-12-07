#!/usr/bin/env bash
# Builds the Rust/WASM game and admin dashboard into one static site:
#   <out>/          the game (crates/game) plus public/ (fonts, icon, manifest, service worker, headers)
#   <out>/admin/    the playtest review dashboard (crates/admin)
set -euo pipefail
out="${1:-dist-rust}"
root="$(cd "$(dirname "$0")/.." && pwd)"
case "$out" in /*) ;; *) out="$root/$out" ;; esac
rm -rf "$out"
(cd "$root/crates/game" && trunk build --release --dist "$out")
(cd "$root/crates/admin" && trunk build --release --public-url /admin/ --dist "$out/admin")
cp -R "$root/public/." "$out/"
for f in "$out"/*.wasm "$out"/admin/*.wasm; do
  printf '%s: %s bytes gzipped\n' "${f#"$out"/}" "$(gzip -9c "$f" | wc -c | tr -d ' ')"
done
