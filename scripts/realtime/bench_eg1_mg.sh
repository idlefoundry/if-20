#!/usr/bin/env bash
# EG1 and MG cost bench (eg1_mg_cost): builds first, waits for the exclusive machine timing lock,
# and records uptime inside it. MS20_COST_CASE selects cases by prefix; MS20_COST_RUNS the runs.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-voice-eg1-mg}"
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example eg1_mg_cost
exec 9>>"$HOME/.cache/daw-timing.lock"
flock -x 9
uptime
result=0
nice -n "$step" ionice -c3 "$CARGO_TARGET_DIR/release/examples/eg1_mg_cost" || result=$?
uptime
exit "$result"
