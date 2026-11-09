#!/bin/bash
# Build outside the lock; time the paced single-thread candidate under it. No audio device.
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo 'usage: bench_filter_hi.sh PERIOD.txt [SECONDS, at least 2]' >&2
    exit 1
fi
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-filter-hi}
export CARGO_BUILD_JOBS=4
nice -n 39 ionice -c3 cargo build --offline --release -p ms20 --example filters_hi
nice -n 39 ionice -c3 flock -x "$HOME/.cache/daw-timing.lock" bash -c '
    set -euo pipefail
    trap "uptime >&2" EXIT
    uptime >&2
    "$1/release/examples/filters_hi" cost "$2" "$3"
' bench-filter-hi "$CARGO_TARGET_DIR" "$1" "${2:-2}"
