Main's D30 and D31 decisions are merged; the exact ordered homotopy gate is implemented in 082c392.
Named tests reject an added singular-matrix warning and a missing fallback completion.
All other warnings, errors, NaN, short vectors and short transients remain failures.
D28's physical start is retained, and the kit's process, slots and lock are unchanged.

The note ran once on omarchy with ngspice 47 at default tolerances, Gear order 2 and a 2 us maximum step.
C6 at 20 ms is 4.193254367616 V; the previous key releases from 20.000 to 20.010 ms.
VCO1 and VCO2 confirm steady cycles at 39.936125 and 39.965065 ms.
EG1 and EG2 settle at 52.022598 and 39.787597 ms and confirm at 62.022598 and 49.787597 ms.
The key is pressed at 70.014 ms, after both conditions, without a kick; the full trace rechecks readiness.
Output pitch is 551.091954 Hz; VCO1 and VCO2 are 551.937315 and 551.169401 Hz.
The full 1.570014 s costs 502.906 CPU s and accepts 1074778 points under a 1745 CPU s limit.
That is 320.319437 CPU seconds per simulated second, 6.773146 percent above the prior rounded 300.
The output rise is 425.510202 ms, with no separate decay at SUSTAIN 1; release is 1.865296 ms and 47.913083 ms to -60 dB.
Those output measures include the two nearby VCOs' relative phase; their RMS window is 1.8125 ms.
docs/work/convergence-d31-note/README.md retains every deck, log, cost, settling measure and audio export.

The common lab measures, three 0.3 s cases and eight-rung solver walk are implemented and tested.
At the loosest rung, reltol 1e-3, trtol 7 and a 4 us maximum step, plain and low-pass transients reach 0.3 s.
They cost 85.909500 and 85.746600 CPU s, accepting 136911 and 137101 points under 600 CPU s bounds.
Both accept the exact D31 fallback and pass D28's startup checks, without other warnings or errors.
The low-pass period check fails exactly with: fewer than five pitch periods
The failed node is lp_out; both VCOs have about 30 measured periods in the same window.
From 130.014 to 185.014 ms, lp_out falls from 0.323121852213 to 0.200983444162 V with zero rising midrange crossings.
The entire 0.3 s trace also has no rising midrange crossings, so no self-oscillation period can be measured.
The bounded run does not identify why the specified filter setting fails to oscillate.
The worker stops at this first study failure, as instructed, without a remedy or tighter setting.
Bright and the remaining rungs were not started; no reference, half-step proof, trapezoidal check or preview is claimed.
No reference or preview constants are selected; the note's default options remain provisional.
docs/work/convergence-study/README.md holds the costs, preliminary measures, failed trace and exact decks and logs.
The initial relative-path launch error was fixed before any circuit analysis started.
All 93 required debug workspace tests pass, with ngspice required; formatting and workspace Clippy pass.
Five measurement tests enforce known values, alignment retaining amplitude, every target, NaN, missing and short inputs.
No part, card, trim, rail, protected record, other branch or remote changed beyond the authorised main merge.
