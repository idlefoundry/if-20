#!/bin/bash
# The REV 1 filters' rate against their predicted pole pair (D115): built outside the timing
# lock, run under it held exclusively, uptime before and after. No audio device.
#
#   scripts/realtime/study_filter_switch.sh SUBCOMMAND [ARGUMENTS...]
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "$#" -lt 1 ]; then
    echo 'usage: study_filter_switch.sh SUBCOMMAND [ARGUMENTS...]' >&2
    exit 1
fi
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-filter-hi-mode}
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example filters_hi_switch
nice -n "$step" ionice -c3 flock -x "$HOME/.cache/daw-timing.lock" bash -c '
    set -euo pipefail
    trap "uptime >&2" EXIT
    uptime >&2
    bin=$1
    shift
    "$bin" "$@"
' study-filter-switch "$CARGO_TARGET_DIR/release/examples/filters_hi_switch" "$@"
