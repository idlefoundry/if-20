#!/bin/bash
# The REV 1 filters and VCA at HI from their own equations, paced at 256 frames and 48 kHz on
# one thread: built outside the timing lock, timed under it held exclusively, uptime before and
# after. No audio device.
#
#   scripts/realtime/bench_filter_hi2.sh PERIOD.txt [SECONDS] [FACTOR]
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "$#" -lt 1 ] || [ "$#" -gt 3 ]; then
    echo 'usage: bench_filter_hi2.sh PERIOD.txt [SECONDS, at least 2] [FACTOR: 2, 4, 8 or hi]' >&2
    exit 1
fi
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-filter-hi-2}
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example filters_hi2
nice -n "$step" ionice -c3 flock -x "$HOME/.cache/daw-timing.lock" bash -c '
    set -euo pipefail
    trap "uptime >&2" EXIT
    uptime >&2
    "$1/release/examples/filters_hi2" cost "$2" "$3" "$4"
' bench-filter-hi2 "$CARGO_TARGET_DIR" "$1" "${2:-2}" "${3:-4}"
