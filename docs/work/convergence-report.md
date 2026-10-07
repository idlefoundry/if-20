The authorised D30 photocoupler card is implemented in f84ab6b; the worker has stopped at the gate.
Only HTV_PHOTO changed; all other cards, typed parts, trims, controls, rails and options are unchanged.
The LED half-wave is smooth at 1e-11 A and zero at zero current.
The light law uses v0 = 1e-4 and v1 = 1e-6, subtracts its dark value and drops D26's floor.
Its power-law derivative is bounded by approximately 11.0943 before division by lit_r.

The unchanged photocoupler device test passes before and after, with its original 2 percent bounds.
Dark conductance changes from 1.010298290853e-8 to exactly 1e-8 S, a -1.019332 percent change.
Lit conductance changes from 3.333433333336e-4 to 3.328365197610e-4 S, or -0.152040 percent.
The 20 ms conductance changes from 2.418003254894e-4 to 2.412969540375e-4 S, or -0.208176 percent.
The native 20 ms light state changes from 0.632120411347 to 0.632120408187, a -3.1606483e-9 difference.
Every fixture inherits a 120 CPU s limit and uses the kit's slots and timing lock.

B and C both reach 25.010 ms on omarchy with ngspice 47, without a timestep collapse or transient abort.
Both fail the existing voice gate because dynamic gmin, true gmin and source stepping fail.
The log reports a singular matrix at x_mvca_photo.light; a transient operating-point fallback then finishes.
No warning acceptance rule was relaxed, and no solver option was changed.
B, with D23's early release, costs 3.652650 CPU s and accepts 12628 points.
C, with D28's 20 ms hold, costs 5.768980 CPU s and accepts 13948 points.
Their smallest saved steps are 15.782483 ns and 45.555299 ps respectively.
Both fallback states begin with C6 at -0.000095235 V and its gate near -5.821297 V.
At 20 ms B leaves C6 at -0.000093359 V; C recovers it to 4.193254367615 V.
The B measuring harness stopped at the unrecovered stepping; B was reanalysed without rerunning it, then C ran once.

The earlier transient aborts are absent, but the light-node startup warning remains unresolved.
No full note, settling confirmation, note pitch or complete-note cost was measured.
No ladder, half-step proof, trapezoidal cross-check or preview was started; no setting is selected or proved.
docs/work/convergence-d30/README.md holds the before/after table and every retained deck, log and setting.
Native rawfiles and CPU wrappers remain locally and are ignored; each run records its machine.
The B and C decks differ from the previous comparison only in the photocoupler card.
Formatting and workspace Clippy pass; all 25 device tests pass, and workspace tests have 84 passes and one startup-warning voice failure.
No protected record, other branch, remote or machine setting was changed.
