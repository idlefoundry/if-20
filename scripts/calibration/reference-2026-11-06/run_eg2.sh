#!/bin/bash
# run_eg2.sh OUT_DIR NAME HOLD ATTACK DECAY SUSTAIN RELEASE NOTES STOP: one EG2 transient
# (examples/eg2_times.rs) into OUT_DIR/NAME.{cir,log,csv}, through scripts/ngspice.sh (Linux workstation).
set -u
cd "$(dirname "$0")/../../.."
E=${CARGO_TARGET_DIR:-$HOME/.cache/target-ms20-k2}/debug/examples/eg2_times
o=$1 n=$2; shift 2
[ -s "$o/$n.csv" ] && grep -q 'ngspice-47 done' "$o/$n.log" 2>/dev/null && exit 0
"$E" "$@" "$o/$n.csv" > "$o/$n.cir" || exit 1
scripts/ngspice.sh -b "$o/$n.cir" > "$o/$n.log" 2>&1 && grep -q 'ngspice-47 done' "$o/$n.log" || { echo "FAIL $n"; exit 1; }
