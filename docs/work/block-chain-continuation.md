# Uniform replay and local cuts

The lead's instruction of 2026-10-07 supersedes the original brief's native-point replay
and L1 whole-voice comparison. This continuation uses centered averages of the native
piecewise-linear trace over uniform intervals, starts at 8 MHz and proves replay against
16 MHz at the receiving group's setting. Coarser rates are tested against both 16 MHz
and their double rate; the first miss ends coarsening. The original study remains history.

The exponential-control load is a linear controlled current of keyboard CV times
`(1 / (100 kohm * range_one) + 1 / (100 kohm * range_two)) / 570`, using the unchanged
matched pair card's beta. Default CV 4.1921 V gives 55.159 nA, flowing out of
`exp_control`. R38 in parallel with R40 gives a 98.08 ohm source resistance.

Local comparisons attach the unchanged downstream input stage to the upstream group.
The two pitch cuts are tested together against the complete logarithmic reference-half
feedback paths, range ladders, null networks and small references. The output halves
of the matched pair belong to the oscillator core and are outside this first stage.
Filter control cuts attach IC12.a and IC12.b with their native feedback and passive sums;
their outputs terminate at the next stage's boundary. The mixer cut attaches the complete
high-pass input core and its feedback, shared supply branch and passive low-pass load.
VCA cuts attach Q19 and its emitter amplifier, volume and phone loads, with the other input
replayed from its recorded group. No circuit part, device card or trim changes.

Pitch-control voltages are projected through CV proportionality and the exponential
pair's thermal voltage to D40's 58 ppm budget. Envelope cuts use their native generator
times. The modulation cut uses native periods, ten harmonics and aligned residual over
twenty cycles. Audio cuts use the original single-VCO D40 measures on their own outputs.
Every comparison retains its exact fixture and replay hashes and full simulator log.

The independent note-control phase prepares the prescribed default note's control
trace and the final note phase reuses its exact cache.
Then filters and output use the prescribed ladder, a half-step reference proof and a
preview choice. Their grid is proved again at the chosen setting. The existing oscillator
reference residual gap stays explicit. A default chain note may be exported as an accuracy
gap render, with 0.5 s hold, a complete 1 s release trace and WAV trimmed at -60 dB if met.

All AGENTS rules remain. Continuous simulations run as long as needed under the kit's
slots and shared timing lock, with the caller's inherited unlimited CPU time.
The worker's initial 3600 and 7200 CPU-second caps were an execution mistake, not a
brief requirement. The 8 MHz oscillator replay was terminated at its imposed cap,
without a complete raw plot or timestep diagnostic; its evidence is retained.
An explicitly identified execution-limit failure receives a new execution identity,
with the same grid and solver. Complete old caches are reused; numerical failures
remain blocked. The stop ledger records identified execution causes separately from
unexplained circuit experiments and prevents launches after three of the latter.
This is a fresh audit after the lead identified the first study's breakpoint cause.
