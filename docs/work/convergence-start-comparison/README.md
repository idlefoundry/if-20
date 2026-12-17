# Release timing and modulation-VCA comparison

Adding the modulation VCA brings the failure in these bounded gates. A,
the twelve sections with D28's 20 ms hold, passes 25.010 ms. C, with that
same start plus the modulation VCA, fails at VCO1 Q5 at 5.320113 ms.
Restoring D23's early release in the thirteen-section B case also fails,
at VCO2 Q8 at 15.003473 us. Thus D28 alone does not fail this gate, and
the original release timing does not make the thirteen sections pass.
This isolates the addition's effect in the tested gates; it does not
identify the device-level cause or prove a longer twelve-section note.

All three operating points need dynamic gmin stepping. Their logs say
`Note: Starting dynamic gmin stepping` followed by
`Note: Dynamic gmin stepping completed`. None converges directly or needs
source stepping. The retained passing D23 twelve-section note also has
exactly those gmin notes. There is no directly converged VCO1 state in the
comparison, so a stepped-versus-direct state difference cannot be measured.

The [run table](run-table.md) records pass or fail, failure device, time,
analysis CPU cost, accepted and rejected points, and smallest saved step.
The [operating-point table](state-table.md) places A, B and C side by side
against the passing [D23 deck](../voice/full/circuit.cir) and
[log](../voice/full/ngspice.log). B and C have exactly equal native initial
values at every saved state node. A differs from C by at most
2.286882e-11 V across those nodes. All three match the old passing note at
the printed log precision. These measurements do not show a different
VCO1 operating-point state selected when the modulation VCA is present.

VCO1's reset is the Q2/Q3/Q4 regenerative transistor network, not a separate
op-amp comparator. Its drive, ramp and divider inputs, reset collector and
pull-up output are tabulated. IC2.a is the separate pulse comparator;
its positive input, negative input and output are also tabulated. Q5 is
the current-sink cascode, with drain at vco1_sink_drain, gate grounded and
source at vco1_sink_source. Calling it the reset JFET in the earlier gate
report was inaccurate; no part or connection was changed here.
C2 is 6.2 nF from +15 V to timing_terminal, with the existing assumed
10 ohm series loss to ramp. Its initial voltage is 5.801091083190 V in A
and 5.801091083212 V in B and C, with positive terminal at +15 V.

The original passing rawfile is unavailable in this worktree; its state
table uses the printed log's approximately six significant digits, while
A, B and C use their native t = 0 points. The historical deck includes
the unused zero-valued absent-white boundary source and earlier unused
comparator and photocoupler card forms. It is historical evidence, not a
fresh fourth matched control. Its twelve typed section elements, controls,
trims and rails match A. No new historical transient was run.

Exactly three new simulations ran on the Linux workstation with ngspice 47, sequentially
through plugin-kit-spice's four slots and shared timing lock, at nice 19
under `ionice -c3`. Each requests 25.010 ms under a 120 CPU s limit, at
25 degrees Celsius, default tolerances, Gear order 2 and a 2 us maximum
step. The controls and trims are unchanged. The next press is at 70.010 ms,
outside these gates; no kick, .ic or UIC is added. No noise fixture is used.
The diagnostic uses the current production deck, removes only the typed
modulation-VCA span for A and changes only the release schedule for B.
Every case saves the same additional operating-point probes.

The source is [start_comparison.rs](../../../crates/ms20-lab/examples/start_comparison.rs),
committed in e84752b. Its tests enforce the exact differences between the
three decks and reject non-finite, short, missing and invalid initial-state
data. `cargo test --offline -p ms20-lab --example start_comparison` passes
all three tests, with `REQUIRE_NGSPICE=1`; the tests start no simulations.
Formatting and workspace Clippy pass. The [test output](tests.log),
[Clippy output](clippy.log), [format output](format.log) and [run output](run.log)
are retained. A fourth workspace-gate transient was not started because
the user bounded this follow-up to three runs.

Each case retains its exact deck, log and settings in [A](A/settings.json),
[B](B/settings.json) and [C](C/settings.json). Native rawfiles and CPU wrappers
remain locally and are ignored. [comparison.json](comparison.json) holds
the complete fresh measurements; [historical.json](historical.json) holds
the original logged-state comparison. The worker has stopped without a
remedy, changed option, extra experiment or convergence setting choice.
