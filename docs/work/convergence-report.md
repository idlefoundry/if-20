The authorised three-run comparison is finished; the worker has stopped without a remedy.
Commit e84752b adds the bounded diagnostic and its three passing tests.
Exactly three simulations request 25.010 ms each on omarchy with ngspice 47.
Each uses the kit's slots and timing lock at nice 19 under ionice class 3, bounded to 120 CPU s.
Cards, typed parts, controls, trims, rails and solver options remain unchanged.
All use Gear order 2, default tolerances and a 2 us maximum step.
Only the modulation-VCA span and the previous key's release schedule distinguish the cases.

A, twelve sections with D28's 20 ms hold, passes; it costs 7.138110 CPU s with 17050 accepted points.
B, thirteen with D23's release at 10 to 20 us, fails at 15.003473309 us at VCO2 Q8.
B costs 0.421387 CPU s with 51 accepted points; its smallest saved step is 3.675057 fs.
C, thirteen with D28's hold, repeats the VCO1 Q5 failure at 5.320112692 ms.
C costs 1.718110 CPU s with 2710 accepted points; its smallest saved step is 22.840417 ps.
A's smallest saved step is 43.926369 ps. All three retain their decks, logs and settings.

Adding the modulation VCA brings failure with D28 fixed; D28 alone passes this gate.
Restoring the old release does not make the thirteen sections pass.
This separates the addition's observed effect without diagnosing its device-level cause.
All three operating points use dynamic gmin stepping, as does the retained passing D23 full note.
No direct operating point or source-stepped point exists in the compared runs.
B and C have exactly equal native initial values across the saved VCO1 state nodes.
A differs by less than 23 pV; all three match the old passing note's printed log precision.
No different VCO1 operating-point state is demonstrated; stepped versus direct cannot be compared.

VCO1's reset uses Q2/Q3/Q4 regeneration; IC2.a is the separate pulse comparator.
Q5 is the current-sink cascode, not the reset JFET as the earlier report called it.
Its drain, grounded gate and source, C2's voltage and both networks' inputs and outputs are tabulated.
docs/work/convergence-start-comparison/README.md links the side-by-side run and state tables.
The old passing deck and log are at hand; its native rawfile is unavailable here.
Native rawfiles for A, B and C remain locally and are ignored.
The three diagnostic tests reject invalid data and enforce exactly the requested deck differences.
Formatting and workspace Clippy pass; no fourth workspace-gate transient was run.
No part, card, trim, option, protected record, other branch, remote or machine setting was changed.
