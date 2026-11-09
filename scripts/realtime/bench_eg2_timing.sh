#!/usr/bin/env bash
# EG2 timing benches: the C40 precursor (eg2_timing_cost, gate logic supplied free),
# the rejected event circuit (eg2_logic_cost) and the complete EG2 (eg2_events_cost).
# Builds first, waits for the exclusive machine timing lock, and records uptime inside it.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-eg2-hi}"
export CARGO_BUILD_JOBS=4
example="${MS20_EG2_EXAMPLE:-eg2_timing_cost}"
case "$example" in
  eg2_timing_cost|eg2_logic_cost|eg2_events_cost) ;;
  *) echo "Unknown EG2 benchmark: $example" >&2; exit 1 ;;
esac
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example "$example"
exec 9>>"$HOME/.cache/daw-timing.lock"
flock -x 9
uptime
result=0
nice -n "$step" ionice -c3 "$CARGO_TARGET_DIR/release/examples/$example" || result=$?
uptime
exit "$result"
