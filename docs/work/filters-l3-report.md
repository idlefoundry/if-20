This report remains in progress on 2026-11-04; the offset solver ladder is running.
Branch w/filters-l3 starts at w/dyadic-grid commit 5f55f44; every run uses omarchy and ngspice 47.
Heavy work uses nice 19, idle I/O priority, four Cargo jobs, shared slots and the shared timing lock.

D54 sets aside the prepared 240 ms half-step fixture and the whole-note experiment; neither was run.
The oscillator-note fixture was prepared before D54 but never simulated; no filter-note fixture was prepared.
The original L3 audio pair is retained and passes both outputs: worst 0.003946 ppm, 0.001053 dB and -72.272883 dB.
Its 1 MHz and 2 MHz members use child CPU 329.110538 s and 1177.651517 s, respectively, and complete 0.3 s.

The lead fixed a common 0.25 us control offset before A started, unchanged across every grid pair and rung.
Native raw hashes and identities match D51 exactly; the unchanged traces supply recomputed native interval means.
Neighbouring knot midpoints define the cells, clipped to zero and 0.3 s; no control knot is added at either endpoint.
The actual minimum written control/audio separation is 2.4999999997943334e-7 s.

A, the offset L3q cure, completes 0.3 s with 1,659,231 finite points; child CPU is 393.959560 s and wall time 1912.541446 s.
The L3e baseline completes with 2,197,717 finite points; child CPU is 508.889841 s and wall time 2232.640286 s.
The 100/200 kHz control pair passes both outputs: worst 0.000111386 ppm, 0.000007989 dB and -115.899006 dB.
Its 200 kHz member uses child CPU 586.603438 s and wall time 2258.866884 s, with 2,287,700 finite points.
The 1/2 MHz audio pair also passes: worst 0.004414 ppm, 0.000791041 dB and -72.654600 dB.
Its 2 MHz member uses child CPU 1209.587691 s and wall time 3706.831529 s, with 3,129,409 finite points.
L1 passes both outputs: worst 0.002678 ppm, 0.000689591 dB and -86.970032 dB; child CPU 384.986729 s, wall 955.361750 s and 1,650,390 finite points.
L3 passes both outputs: worst 0.001441976 ppm, 0.000520198 dB and -89.761112 dB; child CPU 388.097763 s, wall 1414.647714 s and 1,659,218 finite points.
L3h completes with the same comparison values as L3; child CPU is 374.520654 s and wall time 813.844082 s, with 1,659,218 finite points.
The reused L3q cure also passes: worst 0.001249439 ppm, 0.000346249 dB and -93.044023 dB; no second cure simulation runs.
L5 passes both outputs: worst 0.000715351 ppm, 0.000229551 dB and -97.018842 dB; child CPU is 391.270723 s and wall time 1164.831815 s.
L6 passes both outputs: worst 0.000706987 ppm, 0.000064283 dB and -102.356869 dB; child CPU is 306.041785 s and wall time 410.503454 s.
L1 passes its own 1 us half step: worst 0.000000000 ppm, 0.000000000 dB and -197.140586 dB; its control grid also passes, with worst 0.002929900 ppm, 0.000070742 dB and -100.279326 dB. The final audio grid proof is running.

Debug fmt, workspace clippy with warnings denied, and REQUIRE_NGSPICE=1 workspace tests pass after the replay-writer change.
The workspace totals are 162 passed, one existing ignored test, and the three exclusions briefed by the lead.
I excluded every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start as briefed.
I excluded retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs as briefed.
I excluded cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool as briefed.
Two offset-grid tests, two stopping-protocol tests and the raw-validation test pass; logs and hashes identify each check.

Full logs, deck and raw hashes, source identities, exact commands and separate CPU and wall counters are in docs/work/filters-l3-evidence.
Dense decks, raw results and verified native input copies stay in ignored caches; no output-stage study, VCA proof or full-chain reference is included.
Implementation commits are 66e20d6, 404ad48 and d020d8b; a4644d8 records the completed cure.
Evidence commits c82ccd1, 32f72e6, e89c8bd, 4da3743, 8d1a425 and 57071d4 retain the earlier completed phases.
The lead requested a timing-lock pause after the current final audio run; it continues normally, and the pause is excluded from the stop audit. No part, trim, device card, solver rung or ngspice installation changed; nothing was pushed or merged.
