#!/usr/bin/env bash
# Complete real-time REV 1 voice (voice_cost), paced at 48 kHz (MS20_BLOCK_FRAMES=256 or 128).
# Builds first, waits for the exclusive machine timing lock, and records uptime inside it.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/ms20-voice-asm/target}"
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example voice_cost
exec 9>>"$HOME/.cache/daw-timing.lock"
if [ -n "${BENCH_WAIT:-}" ]; then
    flock -x -w "$BENCH_WAIT" 9 || { echo "timing lock not free within ${BENCH_WAIT} s" >&2; exit 75; }
else
    flock -x 9
fi
uptime
result=0
nice -n "$step" ionice -c3 "$CARGO_TARGET_DIR/release/examples/voice_cost" || result=$?
uptime
exit "$result"
