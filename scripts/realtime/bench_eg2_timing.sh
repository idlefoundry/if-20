#!/usr/bin/env bash
# C40 precursor only. The supplied gate logic costs zero; this is not whole-EG2 timing.
# Builds first, waits for the exclusive machine timing lock, and records uptime inside it.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-eg2-hi}"
export CARGO_BUILD_JOBS=4
example="${MS20_EG2_EXAMPLE:-eg2_timing_cost}"
case "$example" in
  eg2_timing_cost|eg2_logic_cost) ;;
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
