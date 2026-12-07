#!/usr/bin/env bash
# Usage: scripts/wait-for-build.sh URL LABEL
# Waits until URL serves the game build in dist/: a new version takes a few seconds to reach every
# edge, and until then a page can pair an old index.html with this build's files. LABEL names the
# site in the error, so the (masked) URL is never printed.
set -euo pipefail
url="$1"
label="$2"
want=$(grep -o 'brass-game-[0-9a-f]*_bg.wasm' dist/index.html | head -1)
got=""
for _ in $(seq 1 36); do
  got=$(curl -s "$url/" | grep -o 'brass-game-[0-9a-f]*_bg.wasm' | head -1 || true)
  if [ "$got" = "$want" ]; then
    sleep 10 # and a little longer, for the edges that answered last
    exit 0
  fi
  sleep 5
done
echo "::error::$label still serves ${got:-nothing recognisable}, not $want, three minutes on."
exit 1
