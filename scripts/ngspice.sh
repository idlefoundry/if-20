#!/usr/bin/env bash
# Runs ngspice 47 with the given arguments in one of the machine's four run slots (the same lock
# files the lab's runs take, plugin_kit_spice::Slot), at nice 19, holding the timing lock shared:
# the machine's rules (the shared-machine rules) for runs made by hand.
#
#   scripts/ngspice.sh -b circuit.cir
#
# `nice -n` is relative, and sessions here start at nice -8: the step is computed so that the run
# sits at 19 whatever the current niceness (docs/decisions.md D6).
set -uo pipefail
dir="${NGSPICE_SLOTS_DIR:-$HOME/.cache/ngspice-slots}"
ng="${NGSPICE:-$HOME/.local/opt/ngspice-47/bin/ngspice}"
step=$((19 - $(nice)))
mkdir -p "$dir"
while :; do
  for i in 0 1 2 3; do
    exec {fd}>>"$dir/slot-$i.lock"
    if flock -n "$fd"; then
      flock -s "$HOME/.cache/daw-timing.lock" nice -n "$step" ionice -c3 "$ng" "$@"
      st=$?
      exec {fd}>&-
      exit $st
    fi
    exec {fd}>&-
  done
  sleep 0.25
done
