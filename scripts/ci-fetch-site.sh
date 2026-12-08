#!/usr/bin/env bash
# CI only. Downloads the "site" artifact (dist/ and crates/worker/build/) that this run's `build`
# job uploads, waiting for it: the browser-test jobs start with `build`, not after it, so their own
# setup is done by the time the site is. Needs GH_TOKEN with actions: read.
set -euo pipefail
export GH_REPO="$GITHUB_REPOSITORY"
for _ in $(seq 1 200); do
  if gh run download "$GITHUB_RUN_ID" --name site --dir . 2>/dev/null; then
    [ -f dist/index.html ] && [ -f crates/worker/build/index.js ] && exit 0
    echo "::error::The site artifact is missing dist/index.html or crates/worker/build/index.js."
    exit 1
  fi
  state=$(gh api "repos/$GH_REPO/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs" --jq '.jobs[] | select(.name == "build") | .conclusion // ""' || true)
  case "$state" in failure | cancelled | skipped)
    echo "::error::The build job ended ($state) without a site to test."
    exit 1
  esac
  sleep 3
done
echo "::error::No site artifact ten minutes on."
exit 1
