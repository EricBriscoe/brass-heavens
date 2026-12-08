#!/usr/bin/env bash
# CI only. Downloads the "site" artifact (dist/ and crates/worker/build/) that this run's `build`
# job uploads, waiting for it: the jobs that use the site start with `build`, not after it, so
# their own setup is done by the time the site is. Needs GH_TOKEN with actions: read.
# It asks GitHub once every two seconds, and not at all for the first while: a dozen jobs wait
# here in every run, and the token has a thousand requests an hour.
set -euo pipefail
export GH_REPO="$GITHUB_REPOSITORY"
run="repos/$GH_REPO/actions/runs/$GITHUB_RUN_ID"
sleep "${1:-15}" # `build` takes longer than this at its fastest
for i in $(seq 1 300); do
  n=$(gh api "$run/artifacts?name=site" --jq '.total_count' 2>/dev/null || echo 0)
  # Listed is not yet downloadable: for a moment after it appears, the download can be a 404.
  if [ "$n" != 0 ] && gh run download "$GITHUB_RUN_ID" --name site --dir .; then
    [ -f dist/index.html ] && [ -f crates/worker/build/index.js ] && exit 0
    echo "::error::The site artifact is missing dist/index.html or crates/worker/build/index.js."
    exit 1
  fi
  if [ $((i % 10)) = 0 ]; then
    state=$(gh api "$run/attempts/$GITHUB_RUN_ATTEMPT/jobs" --jq '.jobs[] | select(.name == "build") | .conclusion // ""' 2>/dev/null || true)
    case "$state" in failure | cancelled | skipped)
      echo "::error::The build job ended ($state) without a site to test."
      exit 1
    esac
  fi
  sleep 2
done
echo "::error::No site artifact ten minutes on."
exit 1
