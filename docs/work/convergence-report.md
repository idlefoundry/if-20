Main's D30 and D31 decisions are merged; the ordered homotopy gate is implemented in 082c392.
It accepts only a completed documented stage, including the exact transient fallback sequence.
Named tests reject an added singular-matrix line and a missing fallback completion.
Other warnings, errors, NaN, short vectors and short transients remain failures.
All 15 voice tests pass with ngspice required; the kit's process, slots and lock are unchanged.

The note ran once on omarchy with ngspice 47, at default tolerances, Gear order 2 and a 2 us maximum step.
The D28 start holds the previous key through 20 ms, then releases it over 10 us.
C6 is 4.193254367616 V at 20 ms in the gate, startup and full trace.
VCO1 and VCO2 confirm steady cycles at 39.936125 and 39.965065 ms.
EG1 and EG2 settle at 52.022598 and 39.787597 ms and confirm at 62.022598 and 49.787597 ms.
The key is pressed at 70.014 ms, after both conditions, and no kick is needed.
The full trace independently confirms the same physical start.

Output pitch is 551.091954 Hz; VCO1 and VCO2 are 551.937315 and 551.169401 Hz.
The full 1.570014 s costs 502.906 CPU s and accepts 1074778 points under a 1745 CPU s limit.
That is 320.319437 CPU seconds per simulated second, 6.773146 percent above the prior rounded 300.
The output rise is 425.510202 ms, with no separate decay at SUSTAIN 1; release is 1.865296 ms and 47.913083 ms to -60 dB.
Those output measures include the two nearby VCOs' relative phase; their RMS window is 1.8125 ms.
docs/work/convergence-d31-note/README.md retains every deck, log, cost, settling measure and audio export.

The three 0.3 s cases and the eight-rung solver walk are implemented in the lab and are running.
One measurement path checks periods, output envelope times, ten harmonics and period-aligned residual.
Five convergence tests pass, including independent known values, each target, NaN and short-input rejection.
The study runner's initial relative-path error was fixed before any circuit analysis started.
No reference or preview setting is selected or proved yet.
No part, card, trim, rail, protected record, other branch or remote was changed beyond the authorised merge.
