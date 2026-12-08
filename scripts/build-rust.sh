#!/usr/bin/env bash
# Builds the Rust/WASM game and admin dashboard into one static site:
#   <out>/          the game (crates/game) plus public/ (fonts, icon, manifest, service worker, headers)
#   <out>/admin/    the playtest review dashboard (crates/admin)
set -euo pipefail
out="${1:-dist}"
root="$(cd "$(dirname "$0")/.." && pwd)"
case "$out" in /*) ;; *) out="$root/$out" ;; esac
rm -rf "$out"
# cargo first, for the game and the dashboard side by side; Trunk then finds both built. (Trunk
# would compile the game's two programs and then the dashboard one after another. Two Trunks at
# once would not do either: they race to download their tools.) cargo locks a target directory
# for the length of a build, so the dashboard has one of its own, target/admin.
compile() { (cd "$root/crates/$1" && cargo build --release --target wasm32-unknown-unknown --bins); }
export -f compile
export root
CARGO_TARGET_DIR="$root/target/admin" bash -c 'compile admin' &
admin=$!
trap 'kill "$admin" 2>/dev/null || true' EXIT
compile game
wait "$admin"
(cd "$root/crates/game" && trunk build --release --dist "$out")
(cd "$root/crates/admin" && CARGO_TARGET_DIR="$root/target/admin" trunk build --release --public-url /admin/ --dist "$out/admin")
cp -R "$root/public/." "$out/"
for f in "$out"/*.wasm "$out"/admin/*.wasm; do
  printf '%s: %s bytes gzipped\n' "${f#"$out"/}" "$(gzip -9c "$f" | wc -c | tr -d ' ')"
done
