# Typed voice timing

These are first-run measurements, at ngspice's default tolerances with Gear order 2
and a 2 us maximum step, at 25 degrees Celsius. The operating point has no .ic
or UIC. Each run uses plugin-kit-spice's four slots and shared timing lock.

The machine is omarchy, AMD Ryzen 7 7800X3D 8-Core Processor. The simulator is ngspice-47.

| Audio seconds | Analysis CPU seconds | CPU seconds per audio second | Accepted points | Saved steps | CPU limit seconds |
|---|---|---|---|---|---|
| 0.005 | 0.6406 | 128.11999999999998 | 2537.0 | 2536 | 120 |
| 0.05 | 5.59354 | 111.87079999999999 | 25044.0 | 25043 | 120 |

For the 0.005 s run, uptime before was `01:43:42 up 6 days, 12:26,  5 users,  load average: 8.83, 8.28, 7.48`; uptime after was `01:43:53 up 6 days, 12:27,  5 users,  load average: 9.68, 8.50, 7.57`.
The smallest saved step was 2e-8 s at 0.0 s. The wall time, including slot waits
and parsing, was 11.661310293 s.


For the 0.05 s run, uptime before was `01:43:53 up 6 days, 12:27,  5 users,  load average: 9.68, 8.50, 7.57`; uptime after was `01:43:59 up 6 days, 12:27,  5 users,  load average: 10.27, 8.64, 7.62`.
The smallest saved step was 2e-8 s at 0.0 s. The wall time, including slot waits
and parsing, was 5.630384179 s.


The command ended with status failed. vco1_ramp has no steady swing: only 0.000000474 V after the kick


The output directory retains each exact executable deck, ngspice log and settings.
The rawfiles remain locally for diagnosis. KLM-128's noise, sample-and-hold,
modulation VCA and wheel are pending transcription; the other twelve sections
join as wired. The absent modulation VCA omits its EG1 control-branch load.
The headphones' R42 and R47 loads are present.

These timings measure silent startup, not the cost of an oscillating sustained note.
No full-note extrapolation is established. The 50 ms run's keyboard CV remains
at -2.855122 V. Both ramps stay near their operating-point values after the
kick; neither completes a cycle. The stored keyboard state is negative at C6
(`keyboard_key_storage`, -2.85987 V in the operating-point log), behind J23 and
IC5. Both logarithmic converters then sit near their positive output limit,
with sums at -0.476854 V and -0.458997 V. This is a startup precondition failure,
not an ngspice convergence error. No tolerances or section parts were changed.

The exact settings and startup observations are in `../work/voice/note.json`;
all panel and trimmer positions are listed in `../work/voice/README.md`.
The note command refuses to press a key before both VCOs have five measured
steady periods. A different initial key condition needs the lead's decision.
