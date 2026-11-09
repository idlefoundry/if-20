#!/usr/bin/env bash
# The whole pitch path in real time (pitch_cost), paced at 256 frames and 48 kHz. Builds first, waits for
# the exclusive machine timing lock, and records uptime inside it.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-vco-hi-2}"
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example pitch_cost
exec 9>>"$HOME/.cache/daw-timing.lock"
flock -x 9
uptime
result=0
nice -n "$step" ionice -c3 "$CARGO_TARGET_DIR/release/examples/pitch_cost" || result=$?
uptime
exit "$result"
