#!/usr/bin/env bash
# Usage: scripts/wait-for-build.sh URL LABEL [SETTLE_SECONDS]
# Waits until URL serves the game build in dist/: a new version takes a few seconds to reach every
# edge, and until then a page can pair an old index.html with this build's files. LABEL names the
# site in the error, so the (masked) URL is never printed. Once the build is seen it waits
# SETTLE_SECONDS more (10 unless given) before returning, for the edges that answered last.
set -euo pipefail
url="$1"
label="$2"
settle="${3:-10}"
want=$(grep -o 'brass-game-[0-9a-f]*_bg.wasm' dist/index.html | head -1)
got=""
for _ in $(seq 1 180); do
  got=$(curl -s "$url/" | grep -o 'brass-game-[0-9a-f]*_bg.wasm' | head -1 || true)
  if [ "$got" = "$want" ]; then
    sleep "$settle"
    exit 0
  fi
  sleep 1
done
echo "::error::$label still serves ${got:-nothing recognisable}, not $want, three minutes on."
exit 1
