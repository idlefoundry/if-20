#!/bin/bash
# run_drive.sh OUT_DIR NAME FLAGS HP_CUT HP_PEAK LP_CUT LP_PEAK SCALE [TRIMS...]: one driven transient of the filters
# and VCA (examples/filter_drive.rs) into OUT_DIR/NAME.{cir,log,csv}, through scripts/ngspice.sh (Linux workstation).
# FLAGS is --reference, --rev2 or -; TRIMS go to filter_drive after OUT.csv; the drive period is OUT_DIR/period.txt (drive_period.py). Skips a finished run.
set -u
cd "$(dirname "$0")/../../.."
E=${CARGO_TARGET_DIR:-$HOME/.cache/target-ms20-k2}/debug/examples/filter_drive
o=$1 n=$2 fl=$3; shift 3
# finished: the log says so and the CSV's last row is whole (a full disk can leave a short file behind a clean log)
done_run() { grep -q 'ngspice-47 done' "$o/$n.log" 2>/dev/null && [ "$(tail -n1 "$o/$n.csv" 2>/dev/null | wc -w)" = 4 ]; }
done_run && exit 0
f=(); [ "$fl" = - ] || f=("$fl")
"$E" "${f[@]}" "$1" "$2" "$3" "$4" "$o/period.txt" "$5" 0.45 "$o/$n.csv" "${@:6}" > "$o/$n.cir" || exit 1
scripts/ngspice.sh -b "$o/$n.cir" > "$o/$n.log" 2>&1 && done_run || { echo "FAIL $n"; exit 1; }
