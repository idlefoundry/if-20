# D31 accepted-homotopy note

Main's D30 and D31 decisions were merged in cc0c192; the lab gate is
implemented in 082c392. The voice accepts only the complete, ordered
homotopy sequence reaching direct convergence, dynamic gmin, true gmin,
source stepping, or the transient operating-point fallback. The pinned
kit remains unchanged: the lab reads a fallback rawfile only when the
kit's error is exactly the three known failed-stage warnings and the
complete log passes D31. No singular matrix, other warning, error,
timestep collapse, NaN, short vector or short transient is accepted.

`voice_homotopy_gate_rejects_added_singular_matrix` adds the singular-matrix
line to a retained real fallback log and rejects it.
`voice_homotopy_gate_rejects_missing_fallback_completion` removes the
fallback completion and rejects it. The ordered-stage test covers all
five successful paths, wrong order, unknown warnings, errors, timestep
failure, NaN and missing normal exit. All 15 voice tests pass with
ngspice required; [test output](voice-tests.log) is retained.

The note ran once, on the Linux workstation with ngspice 47, at nice 19 and ionice class
3, through the kit's four slots and shared timing lock. It keeps D28's
20 ms held start, the thirteen connected sections under D29, default
controls and provisional trims, default tolerances, Gear order 2 and a
2 us maximum step. Its 25.010 ms gate and 70.010 ms startup each have a
120 CPU s bound. The full 1.570014 s note has a 1745 CPU s bound. All
three analyses accept the exact transient operating-point fallback;
there is no other diagnostic. Every deck, log and setting is retained.

| Run | Simulated s | Analysis CPU s | CPU s per simulated s | Accepted points | CPU limit s |
|---|---|---|---|---|---|
| Gate | 0.025010 | 5.422300 | 216.805278 | 13947 | 120 |
| Startup | 0.070010 | 19.113500 | 273.010998 | 43236 | 120 |
| Full note | 1.570014 | 502.906000 | 320.319437 | 1074778 | 1745 |

C6 at 20 ms is 4.193254367616 V in all three runs. In the full trace,
VCO1 and VCO2 first confirm ten steady cycles at 39.936125 and
39.965065 ms, measured after the previous key's release at 20.010 ms.
EG1's last output settles at 52.022598 ms and confirms at 62.022598 ms;
EG2's last output settles at 39.787597 ms and confirms at 49.787597 ms.
These are the unchanged 0.1 percent conditions and 10 ms envelope
confirmation windows. The key is pressed at 70.014 ms, after all four
conditions, and no oscillator kick is needed. The full note independently
rechecks readiness before its press.

Output pitch is 551.091954 Hz by normalised autocorrelation; VCO1 and
VCO2 are 551.937315 and 551.169401 Hz. The full note costs 320.319437
CPU seconds per simulated second, 6.773146 percent above the prior
rounded 300 CPU s/s, or 7.366128 percent above its recorded 298.343101.
The old twelve-section note's output was 551.286079 Hz; this is a
-0.194125 Hz change. This comparison includes D28's changed start and
D29's connected modulation-VCA load, as well as D30's card.

The same output-envelope estimator gives a 425.510202 ms 10-to-90-percent
rise, no separately resolved decay at SUSTAIN 1, a 1.865296 ms
90-to-10-percent release and 47.913083 ms to -60 dB. Its RMS window is
one VCO1 period, 1.8125 ms. These describe the combined output; the two
nearby oscillator frequencies make its amplitude depend on their relative
phase, so these are not measurements of EG1's or EG2's capacitor timing.
The listening WAV removes DC and applies 5 ms fades, without normalisation.
The raw and listening exports last 0.617927083 s; cost uses the complete
simulated interval. The smallest full-run saved step is 1.238565 ps.

[Complete note metadata](note.json), [timing](timing.md), [command output](command.log),
[raw audio](voice.wav), and [listening audio](voice-listen.wav) are retained.
Native rawfiles and CPU wrappers remain locally and are ignored. No part,
card, trim, rail, protected record or remote was changed by this step.

All 93 required workspace tests, formatting and workspace Clippy pass.
The subsequent study stops at an unmeasurable low-pass self-oscillation
period; the [study report](../convergence-study/README.md) retains the bounded evidence.
