#!/usr/bin/env bash
# The two VCO reset loops only: a subtotal of D114, not the requested pitch path.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-vco-hi}
export CARGO_BUILD_JOBS=4
export TMPDIR=${TMPDIR:-$HOME/.cache/ms20-rt-vco-hi/tmp}
mkdir -p "$TMPDIR"
step=$((19 - $(nice)))
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example vco_reset_cost
nice -n "$step" ionice -c3 flock -x "$HOME/.cache/daw-timing.lock" bash -c '
    set -euo pipefail
    trap "uptime >&2" EXIT
    uptime >&2
    "$1/release/examples/vco_reset_cost"
' bench-vco-reset "$CARGO_TARGET_DIR"
