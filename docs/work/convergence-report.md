The authorised Norton-form HTV_PHOTO change is committed in 63b054b.
A physical 0.02 ohm resistor connects light to ground beside its 1 F capacitor.
The behavioural source supplies target / tau; the full-strength equation and 20 ms time constant are unchanged.
D30's smooth LED drive and optical law remain, and no other card, part, trim or option changed.

The unchanged photocoupler device test passes with its original 2 percent bounds.
Against the retained smooth-only D30 result, dark and lit conductance change by exactly zero.
They remain 1e-8 S and 3.3283651976101573e-4 S respectively.
At 20 ms conductance is 2.4129695403746290e-4 S, a -2.439454888092385e-19 S change.
The light state is 0.6321204081865371, a -9.992007221626409e-16 change.
The dark state remains zero; the lit state changes by -1.110223024625157e-16.
These differences are at numerical roundoff, and the test inherits a 120 CPU s limit.

B and C each ran once for 25.010 ms, under a 120 CPU s limit, on omarchy with ngspice 47.
Both reach the end without a timestep collapse or transient abort, but both gates fail startup warnings.
Neither operating point converges directly, by gmin or by source stepping; transient operating-point fallback succeeds.
Both logs report exactly: Warning: Dynamic gmin stepping failed
Both logs report exactly: Warning: True gmin stepping failed
Both logs report exactly: Warning: source stepping failed
The earlier singular-matrix warning at x_mvca_photo.light is gone; no replacement node is named.
B costs 3.661580 analysis CPU s and accepts 12631 points, with 91 rejected points.
C costs 5.448840 analysis CPU s and accepts 13947 points, with 576 rejected points.
Their smallest saved steps are 15.979360 ns and 52.756376 ps respectively.
C6 at 20 ms is -0.000093359036 V in B and 4.193254367616 V in C.
Their initial fallback C6 voltage is -0.000095234879 V.
The B and C decks differ from their previous D30 decks only in HTV_PHOTO.
Default tolerances, Gear order 2 and the 2 us maximum step remain unchanged.

The worker stopped at the remaining warnings, as instructed; no further remedy was tried.
No note, settling confirmation, pitch, full-note cost, ladder, half-step proof or preview was measured.
No reference or preview setting is selected or proved.
docs/work/convergence-d30-norton/README.md holds all device deltas, exact warnings, decks, logs and costs.
Native rawfiles and CPU wrappers remain locally and are ignored; every run records its machine.
No protected record, other branch, remote or machine setting changed.
Formatting and workspace Clippy pass; all 25 device tests pass.
The required debug workspace tests finish with 84 passes and the same warning-rejected voice gate.
