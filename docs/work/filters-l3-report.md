This report is in progress on 2026-11-04; the D54 cure passes and its conditional ladder is running.
The branch w/filters-l3 starts at w/dyadic-grid commit 5f55f44; all preparation and runs use omarchy.
Heavy work uses nice 19, idle I/O priority and four Cargo jobs, through the shared ngspice slots and timing lock.

The original 1 MHz L3 member completes 0.3 s, with 1,509,388 finite points.
Its metered child CPU is 329.110538 s, wall time 548.913918 s, and ngspice's analysis counter 543.273 s.
The 2 MHz member also completes 0.3 s, with 3,009,517 finite points, child CPU 1177.651517 s and wall time 5027.670087 s.
The retained L3 audio pair passes on both outputs: worst period error 0.003946 ppm, harmonic error 0.001053 dB and residual -72.272883 dB.
The prepared 240 ms half-step fixture was never run, and no whole-note simulation started.
The unused oscillator-note fixture and its retained control prefix remain evidence, not a completed note.
D54 sets aside the L3 fallback because its coincident knots predict the same failure beyond 0.5 s.

The lead clarified the offset before A started: every new control grid uses k / rate + 0.25 us.
This keeps the same control input in both members of the 1/2 MHz audio comparison and the 100/200 kHz control comparison.
The native raw hashes and identities match D51; interval means use neighbouring knot midpoints and cover zero through 0.3 s.
There is no control knot at zero or the endpoint; PWL holds its first and last mean outside the offset knots.
The cure keeps the original L3q solver, 1 MHz audio replay, cards, trims and all other fixture bytes.
Its actual minimum written control/audio knot separation is 2.4999999997943334e-7 s.
A completes 0.3 s with 1,659,231 finite points and passes the complete log, hash, saved-node and step checks.
Its child CPU is 393.959560 s, wall time 1912.541446 s, and ngspice's analysis counter 1857.01 s.
The offset L3e baseline also completes 0.3 s, with 2,197,717 finite points and child CPU 508.889841 s.
Its wall time is 2232.640286 s and ngspice's analysis counter 2153.42 s; its full readback checks pass.
The 100/200 kHz control pair at L3e passes on both outputs: worst period error 0.000111386 ppm, harmonic error 0.000007989 dB and residual -115.899006 dB.
The 200 kHz member uses child CPU 586.603438 s and wall time 2258.866884 s; its 2,287,700 saved points are finite.
The 1/2 MHz audio pair at L3e passes on both outputs: worst period error 0.004414 ppm, harmonic error 0.000791041 dB and residual -72.654600 dB.
Its 2 MHz member has 3,129,409 finite points, child CPU 1209.587691 s and wall time 3706.831529 s; the solver ladder is now running.

Debug fmt and workspace clippy with warnings denied pass after the replay-writer change.
REQUIRE_NGSPICE=1 workspace tests pass: 162 passed, one existing ignored test, and three named exclusions.
Excluded as briefed: every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start.
Excluded as briefed: retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs.
Excluded as briefed: cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.
Two written-grid and interval-mean tests and two stopping-protocol tests pass; the existing raw validation test also passes.
The protocol keeps a single failed rung in the walk, counts distinct misses, and blocks all launches after the third.

Full logs, hashes, CPU and wall counters, exact commands and source identities are in docs/work/filters-l3-evidence.
Dense decks and raw files remain in its ignored cache directories; no output-stage or VCA study or full-chain reference is included.
Commit 66e20d6 prepares the original study; c82ccd1 records its completed 1 MHz member and initial checks.
Commit 404ad48 prepares the quarter-microsecond cure; d020d8b records the updated checks and stopping protocol.
No part, trim, card, solver rung or ngspice installation changed; nothing was pushed or merged.
