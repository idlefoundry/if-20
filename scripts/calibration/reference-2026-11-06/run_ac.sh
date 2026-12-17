#!/bin/bash
# run_ac.sh NAME HP_CUT HP_PEAK LP_CUT LP_PEAK [VR7 VR8]: one AC sweep into /tmp/k2ac/runs/NAME.csv (Linux workstation)
cd ~/Code/ms20-circuit-w-k2-reference
E=$HOME/.cache/target-ms20-k2/debug/examples/filter_ac
n=$1; shift; a=("$@")
$E "${a[0]}" "${a[1]}" "${a[2]}" "${a[3]}" /tmp/k2ac/runs/$n.csv "${a[@]:4}" > /tmp/k2ac/runs/$n.cir || exit 1
scripts/ngspice.sh -b /tmp/k2ac/runs/$n.cir > /tmp/k2ac/runs/$n.log 2>&1 || { echo FAIL $n; exit 1; }
