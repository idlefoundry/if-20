#!/bin/bash
# run_ac2.sh NAME HP_CUT HP_PEAK LP_CUT LP_PEAK VR7 VR8 R91 R129: one AC sweep with the cutoff resistors set
cd ~/Code/ms20-circuit-w-k2-reference
E=$HOME/.cache/target-ms20-k2/debug/examples/filter_ac
n=$1
$E $2 $3 $4 $5 /tmp/k2ac/runs2/$n.csv $6 $7 > /tmp/k2ac/runs2/$n.cir || exit 1
grep -q '^r_hp_r91 ' /tmp/k2ac/runs2/$n.cir && grep -q '^r_lp_r129 ' /tmp/k2ac/runs2/$n.cir || { echo "R91/R129 lines missing"; exit 1; }
sed -i -E "s/^(r_hp_r91 [^ ]+ [^ ]+ )[^ ]+/\1$8/; s/^(r_lp_r129 [^ ]+ [^ ]+ )[^ ]+/\1$9/" /tmp/k2ac/runs2/$n.cir
scripts/ngspice.sh -b /tmp/k2ac/runs2/$n.cir > /tmp/k2ac/runs2/$n.log 2>&1 || { echo FAIL $n; exit 1; }
