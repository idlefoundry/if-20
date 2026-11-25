#!/usr/bin/env bash
# The noise source, the ring modulator and the mixer at HI (audio_cost), paced at 256 frames and
# 48 kHz. Builds first, waits for the exclusive machine timing lock, and records uptime inside it.
# BENCH_WAIT (seconds), if set, bounds the wait for the lock (exit 75 when it is not free in time).
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/ms20-rtva/target}"
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example audio_cost
exec 9>>"$HOME/.cache/daw-timing.lock"
if [ -n "${BENCH_WAIT:-}" ]; then flock -x -w "$BENCH_WAIT" 9 || { echo "timing lock not free within ${BENCH_WAIT} s" >&2; exit 75; }; else flock -x 9; fi
uptime
result=0
nice -n "$step" ionice -c3 "$CARGO_TARGET_DIR/release/examples/audio_cost" || result=$?
uptime
exit "$result"
