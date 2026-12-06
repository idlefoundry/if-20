#!/usr/bin/env bash
# Waits for the workspace CI (.github/workflows/ci.yml) to pass on one commit, on all three
# systems, before release.yml may put that commit's installers into a draft release:
#
#   packaging/ci-gate.sh <commit SHA>
#
# Passes when a ci.yml run for the commit has concluded successfully with its macOS, Windows
# and Linux jobs (a v* tag's push, or a manual run with run_native, runs all three). Fails at
# once when no such run is queued or in progress and none succeeded, and after
# $IF20_CI_WAIT_MINUTES (default 110) otherwise. Needs gh with a token that can read Actions,
# and GITHUB_REPOSITORY (owner/name).
set -euo pipefail

sha="${1:?usage: ci-gate.sh <commit SHA>}"
repo="${GITHUB_REPOSITORY:?set GITHUB_REPOSITORY (owner/name)}"
wait_minutes="${IF20_CI_WAIT_MINUTES:-110}"
poll_seconds="${IF20_CI_POLL_SECONDS:-60}"
deadline=$(($(date +%s) + wait_minutes * 60))

while :; do
    # id, status and conclusion of every ci.yml run for the commit.
    runs="$(gh api "repos/$repo/actions/workflows/ci.yml/runs?head_sha=$sha&per_page=50" \
        --jq '.workflow_runs[] | "\(.id) \(.status) \(.conclusion)"')"
    pending=0
    while read -r id status conclusion; do
        [ -n "${id:-}" ] || continue
        if [ "$status" != completed ]; then
            pending=1
            continue
        fi
        [ "$conclusion" = success ] || continue
        # The run's jobs: all three systems, each successful.
        ok="$(gh api "repos/$repo/actions/runs/$id/jobs?per_page=50" \
            --jq '[.jobs[] | select(.conclusion == "success") | .name] | map(select(. == "macOS" or . == "Windows" or . == "Linux")) | unique | length')"
        if [ "$ok" = 3 ]; then
            echo "ci-gate.sh: CI run $id passed on macOS, Windows and Linux for $sha"
            exit 0
        fi
        echo "ci-gate.sh: CI run $id passed, but not on all three systems (a Linux-only run)"
    done <<< "$runs"
    if [ "$pending" = 0 ]; then
        echo "ci-gate.sh: no CI run for $sha passed on all three systems, and none is running." >&2
        echo "  Run CI on the tag (Actions, CI, Run workflow, run_native) and this workflow again." >&2
        exit 1
    fi
    if [ "$(date +%s)" -ge "$deadline" ]; then
        echo "ci-gate.sh: CI for $sha still running after $wait_minutes minutes" >&2
        exit 1
    fi
    echo "ci-gate.sh: CI for $sha is still running; checking again in $poll_seconds s"
    sleep "$poll_seconds"
done
