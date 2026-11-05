The task stopped at the required whole-L1 comparison under the brief's over-budget-cut rule.
No part, device card, trim, solver rung, decision or status record was changed.
D56's filter check at 0.5 us passes against its original L1 inputs: worst 0.002534 ppm,
0.000194 dB and -97.918807 dB. It uses 386.591366 s of child CPU.
The complete output group qualifies at L1 against L3e, with an active 0.25 us refinement
and both grids repeated at L1. Its twelve runs use 4470.337687 s of child CPU.
The L1 baseline has 0.000480 dB harmonic error and -97.084970 dB residual.
All written control/audio replay knots are separated; the named Rust test checks D54.

On current factory trims, control L1 and oscillators L3 complete the 1.570014 s default
note and pass their native start guards, using 157.655762 and 858.693163 s of child CPU.
The note holds the key 0.5 s and retains 1 s after release, with D28's held start.
The all-L1 single-VCO diagnostic reuses the identical control deck and completes its
oscillators and whole voice, using 462.017119 and 598.267945 s of additional child CPU.
Native envelope time errors are at most 0.010422 percent, below 0.1 percent.
Both native VCO period errors fail: 105.888627 and 348.886192 ppm against 58 ppm.
The measurement window was fixed before the runs at 0.130014 to 0.185014 s.

The first divergence is in the oscillator group, whose controls are replayed and whose
filter input load is modeled. A unique electrical cut is not isolated. Native steady
input projections are only 0.775 and 8.542 ppm, while cycle-period RMS variation is
430 to 1205 ppm. Initial CV states differ and both L1 oscillator start guards fail.
D41 reset jitter and startup sensitivity therefore confound an electrical-cut claim.
The lead must decide how to separate these effects before further experiments.

I interrupted the running calibrated filter simulation after this failure. SIGINT skipped
its raw write and rusage; the old runner then lost final wait4 CPU and wall counters.
Its final simulated time and device are unknown; its last observed process CPU is 00:52:48.
This is an intentional stop, not a reported collapse. The runner now preserves counters
on validation errors and rejects cases after the stop; the named Python test enforces both.
Whole-voice metadata was corrected to all 42 saved columns; no simulation was repeated.
No full chain, main-output comparison or WAV was completed. preview.md records that status.

The chain-note-evidence result index retains logs, hashes, solver settings and CPU times;
its ignored cache is approximately 3 GiB at this worktree's docs/work/chain-note-evidence/cache.
Completed new runs use 6933.563042 s of child CPU, excluding the stopped run and old inputs.
Fmt and all-target clippy pass. REQUIRE_NGSPICE=1 workspace tests pass: 168 tests, one existing
ignore, excluding the three named patch tests in checks.json. Five driver and three Python tests pass.
Implementation and evidence commits span b927505 through 061b625; filter proof is 6a889f9,
output qualification d0d9e3a, and the recorded stop with native diagnostics is 061b625.
