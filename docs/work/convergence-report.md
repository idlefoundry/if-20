The study now has the three authorised cases: plain, bright and driven low-pass near oscillation.
The driven case uses VCO1 sawtooth at level 10, VCO2 at 0, low-pass cutoff 5 and peak 10, and the high-pass open.
Its independent SIGNAL OUT period detector is implemented with finite-data and short-input guards.
The new device-independent test recovers a known period through slow DC drift within 5 ppm.
The six convergence tests enforce all measures, each target and the prescribed panel settings.
The low-pass self-oscillation check is pending factory 7-4 calibration of VR8; its circuit question was not investigated.

Exactly two new study transients ran, sequentially on omarchy with ngspice 47 under 1200 CPU s limits.
Both use Gear order 2, reltol 1e-3, trtol 7 and a 4 us maximum step; both reach 0.3 s.
Plain uses the accepted transient operating-point fallback; bright uses completed dynamic gmin stepping.
Neither has a singular matrix, unaccepted warning, error, timestep collapse, NaN or short trace.
Plain passes its startup guard, costing 83.572300 CPU s and accepting 136911 points.
Its C6 is 4.193254367621 V at 20 ms, and all startup conditions meet by 62.023888 ms before the key at 70.014 ms.
Its preliminary VCO periods are 1.811423018627 and 1.813882185237 ms.

Bright completes its transient but fails the unchanged pre-key physical guard.
Its exact error is: vco2_ramp is not steady over ten cycles: mean-period spread 0.0008063319239204336, cycle-to-cycle change 0.001086326327766285
It costs 185.138000 CPU s, accepts 217266 points, rejects 57626 and saves a minimum 26.686700 ps step.
C6 is 4.193254589346 V at 20 ms; VCO1 passes, and both envelopes confirm released by 62.724291 ms.
VCO2's final pre-key ten cycles span 65.266529 to 69.814077 ms.
Two adjacent periods, 454.388131653161 and 454.881745443600 us, change by 0.108632633 percent against the 0.1 percent limit.
It initially meets the period limits, but fails that final window; the cause of the variation is not established here.
The retained native reader repeats the guard failure without starting another simulation.

The worker stops at this failed guard; no driven-case transient, tighter rung, changed start, part, card or trim was tried.
No tight all-case comparison, reference choice, half-step proof, trapezoidal check, preview setting or speed-up is claimed.
No reference or preview constant is selected; the note's default options remain provisional.
docs/circuit/convergence.md and docs/work/convergence-driven-study/README.md retain the ladder, costs, measures and pending calibration check.
Every exact deck, log, setting, startup evidence and required check output is retained; native rawfiles remain locally and are ignored.
The accepted full D31 note remains recorded: C6 4.193254367616 V, both VCOs steady by 39.965065 ms and envelopes confirmed by 62.022598 ms.
Its output pitch is 551.091954 Hz; 502.906 CPU s for 1.570014 s is 320.319437 CPU s/s, 6.773146 percent above the prior rounded 300.
Only study code, tests and reports changed; protected records, other branches and remotes remain untouched.
All 94 required debug workspace tests pass with ngspice required; formatting and workspace Clippy pass.
