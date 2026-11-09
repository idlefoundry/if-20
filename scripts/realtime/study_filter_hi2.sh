#!/bin/bash
# One change of the HI REV 1 filters' optimisation study (docs/realtime/cost.md): its cost,
# paced under the exclusive timing lock (bench_filter_hi2.sh), and its fidelity, every ms20 test
# with ngspice required, both with the same options. Writes docs/realtime/rt-filter-hi-2/study/NAME.*
#
#   scripts/realtime/study_filter_hi2.sh NAME FACTOR 'OPTIONS' [BENCH_BINARY]
#
# OPTIONS is MS20_HI_OPTIONS (`rev1::Options::from_env`), empty for the defaults. BENCH_BINARY
# times another build of examples/filters_hi2 (the baseline's) instead of this tree's.
set -uo pipefail
cd "$(dirname "$0")/../.."
name=$1 factor=$2 options=$3 binary=${4:-}
out=docs/realtime/rt-filter-hi-2/study
mkdir -p "$out"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-filter-hi-2}
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
if [ -z "$binary" ]; then
    nice -n "$step" ionice -c3 cargo build --offline --release -q -p ms20 --example filters_hi2 || exit 1
    binary=$CARGO_TARGET_DIR/release/examples/filters_hi2
fi
MS20_HI_OPTIONS=$options nice -n "$step" ionice -c3 flock -x "$HOME/.cache/daw-timing.lock" bash -c '
    trap "uptime >&2" EXIT
    uptime >&2
    "$1" cost crates/ms20/tests/fixtures/rt-filter-hi-period.txt 2 "$2"
' study "$binary" "$factor" > "$out/$name.csv" 2> >(grep -v plugin_kit > "$out/$name.log")
echo "bench exit $?" >> "$out/$name.log"
MS20_HI_OPTIONS=$options MS20_HI_NATIVE=$((48000 * factor)) REQUIRE_NGSPICE=1 \
    nice -n "$step" ionice -c3 cargo test --offline -p ms20 -- --nocapture > "$out/$name-tests.full" 2>&1
status=$?
grep -E 'test result|panicked|ceiling|beyond|a solve|^\||sweep:|VCA law|largest|tolerance|FAILED' "$out/$name-tests.full" > "$out/$name-tests.log"
rm -f "$out/$name-tests.full"
echo "tests exit $status" >> "$out/$name-tests.log"
tail -1 "$out/$name-tests.log"
