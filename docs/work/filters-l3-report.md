D54's offset cure and the full filter ladder pass on the Linux workstation with ngspice 47.
The chosen setting is L1: Gear order 2, reltol 1e-3, trtol 7 and a 2 us maximum step, with 100 kHz control and 1 MHz audio.
This qualification covers the 0.3 s single-VCO filter fixture, not the whole 1.570014 s default note or every patch.

D54 sets aside the prepared 240 ms fallback comparison and the whole-note experiment; neither was simulated.
The oscillator-note fixture was prepared before D54, but no filter-note fixture was prepared.
The original zero-offset L3 audio pair completes and passes both outputs: worst 0.003946 ppm, 0.001053 dB and -72.272883 dB.
Its 1 MHz and 2 MHz members use 329.110538 s and 1177.651517 s of child CPU, respectively.

The lead fixed the common 0.25 us control offset before A started; every rung, half step and pair member retains it.
Native raw hashes and identities match D51; the D49 Korg35 cards, original traces and original trims are unchanged.
Recomputed means integrate native segments between neighbouring knot midpoints, with boundary cells clipped to zero and 0.3 s.
No control knot is added at either endpoint; the actual minimum written control/audio separation is 2.4999999997943334e-7 s.
The written-deck hash audit proves each grid pair changes only its prescribed replay sources and every half-step input stays fixed.

A, the only offset L3q cure run, completes with 1,659,231 finite points, child CPU 393.959560 s and wall time 1912.541446 s.
L3e and all six prescribed candidates, L1, L3, L3h, reused L3q, L5 and L6, complete and pass on both hp_out and lp_out.
At L3e, the control pair's worst errors are 0.000111386 ppm, 0.000007988 dB and -115.899006 dB; the audio pair gives 0.004413711 ppm, 0.000791041 dB and -72.654600 dB.
L1 against L3e gives 0.002677364 ppm, 0.000689591 dB and -86.970032 dB; its own 1 us half step gives zero period and harmonic differences and -197.140586 dB residual.
The repeated L1 control grid passes at 0.002929900 ppm, 0.000070742 dB and -100.279326 dB; its audio grid passes at 0.002464570 ppm, 0.001099013 dB and -72.056250 dB.
Every comparison meets D40's 58 ppm and 0.1 dB targets and the owner-accepted D47 -55 dB residual target on both outputs.
Native periods use 0.130014 to 0.185014 s; harmonics and aligned residual use twenty cycles through the existing 96 kHz conversion.
Envelope timing remains an upstream-generator measure; filters have no independent startup guard or filter-output envelope timing claim.

The twelve offset simulations use 6114.735536 s of child CPU in total; every record separates wait4 user/system CPU from wall and ngspice's analysis counter.
Full logs, hashes, exact commands, offsets, source identities and individual measures are in docs/work/filters-l3-evidence; offset/results.json indexes the final runs and proofs.
Dense decks, native raw plots and verified exact input copies remain in ignored caches; the setting and tables are in docs/circuit/block-chain.md.
The lead requested a timing-lock pause after the final audio run; it finished normally, and only permitted no-lock measurement and reporting followed.
The requested pause is excluded from the stop audit; no new simulation or timing-lock work starts until the lead sends lock free.

Debug fmt, workspace clippy with warnings denied, and REQUIRE_NGSPICE=1 workspace tests pass after the final Rust change: 162 passed, one existing ignored, and three briefed exclusions.
I excluded every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start as briefed.
I excluded retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs as briefed.
I excluded cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool as briefed.
The two offset-grid example tests, two stopping-protocol tests and raw-validation test also pass; offset-checks.json retains commands and hashed logs.
The branch starts at 5f55f44; implementation commits are 66e20d6, 404ad48 and d020d8b, and a4644d8 records the completed cure.
Ladder completion is committed through 8b94ad9, the half step in 88c9d98, chosen control grid in b8f8cf9, fixed-input audit in d532d86, requested pause in ec09142, and final audio grid and setting in 04309af.
No part, trim, device card, solver rung or ngspice installation changed; all heavy work used nice 19, idle I/O priority, four Cargo jobs and the shared slots on the Linux workstation.
The output stage and remaining VCA cuts are the next task; CUTS_VALIDATED stays false, and nothing was pushed or merged.
