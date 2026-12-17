The pitch task stopped under the brief's scope rule. No screw was adjusted.
Trims::FACTORY remains unchanged, and no new factory solution is claimed.
The branch is w/calibration-2, from w/block-chain at 48ac382.

Commit d98b223 adds pitch-chain calibration using the existing block runner.
Control uses L1, oscillators L3, and control replay is 100 kHz.
Every note checks both groups, including keyboard-voltage notes.
The ten-cycle 0.1 percent start guard and adjustment tolerances are unchanged.
All files were made on the Linux workstation with ngspice 47 through the kit's shared slots.
Builds and simulations used nice 19, idle I/O, four Cargo jobs and their own target.

At midpoints, VCO1 C-1 is 142.417975 Hz and C-4 is 1135.175434 Hz.
VCO2 C-4 is 1170.274256 Hz. Each accepted reading has 25 complete cycles.
Their largest previous-note period deviation is 0.007511 percent.
Their largest adjacent-cycle change is 0.009373 percent; both limits are 0.1 percent.
VCO2 C-1 reports a timestep failure naming j_vco2_q8 at 389.923 ms.
The first ignored test fails after 1959.75 seconds: 0 passed, 1 failed, exit 101.
Its trace and both replay sources reach exactly 0.38992343744205726 s.
The rounded tran stop asks for another 42.743586 femtoseconds.

Commit 3a54846 matches new replay endpoints to the serialized tran stop.
It reuses complete caches and keeps unidentified failures blocked.
Its endpoint and cache-policy regression passes; native correction validation does not.
The corrected ignored attempt reused the three accepted notes before being interrupted.
Its driver and simulator were stopped by exact PIDs after separate command-line checks.
The incomplete cache has terminated.json, with no numerical or passing result claimed.

The required debug workspace run on d98b223 ends with 114 passed, 2 failed and 1 ignored.
Both patch tests fail with "patch gate requires host load below 24".
They are cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool
and every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start.
I treated changing that separate patch workflow as outside this pitch brief and stopped.
The patch code is untouched; Cargo's later test binaries were not run after its failure.
Formatting and workspace Clippy pass on 3a54846. No final workspace pass is claimed.

Sections 7-2 and 7-3 remain incomplete; 7-4 was not run, awaiting the filter group.
Commit cc77259 records the method, all 32 unrun scale checks and compact JSON evidence.
Native caches and all three run logs remain under target/calibration-2 and target/.
Proposal: the lead resolves the patch load policy and reviews the endpoint fix before resuming.
This report is committed separately after d98b223, 3a54846 and cc77259.

Resumption authorised by the lead on 2026-11-04 starts a fresh stop-rule count.
The lead accepts 3a54846 and the identified 42.7 fs endpoint mismatch.
The corrected VCO2 C-1 note is resumed from the existing cache; another failure stops it.
The prior interrupted attempt and its termination marker remain retained separately.
The two named patch tests are not run because of their correct load guard.
The prescribed workspace command skips exactly those two tests and runs later binaries.
The patch code and its guard remain unchanged under the lead's explicit instruction.
The corrected VCO2 C-1 note completes at 0.3899234374421 s and passes both start guards.
Its midpoint output is 146.762548065 Hz over 26 cycles, with 0.001464 percent spread.
This validates the accepted endpoint correction natively; the fresh failure count stays zero.
The midpoint keyboard's three half errors are -0.096156, -0.075425 and +0.038458 percent.
All meet 0.1 percent; the ordered VCO1 high/low adjustment starts from this baseline.
The prescribed resumed workspace check passes: 163 passed, 0 failed and 1 ignored.
Every later test binary runs; two tests are not run because of the load guard:
cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool
and every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start.
The first VCO1 high/low pair meets both endpoint bounds at -0.762790 and -0.737697 cents.
Its positions remain provisional while VCO2, the keyboard and the full checks run.
The first VCO2 pair meets both endpoint bounds at -0.853436 and -0.089381 cents.
Procedure 7-3 follows, before all four Cs and the unchanged confirming pass.
The first 7-3 pass meets all three half bounds with VR4 and VR3 unchanged at 0.5.
The first complete VCO1 check has C-3 at +2.066889 cents, requiring the paired solve.
All four measurement guards pass; the 2-cent and 0.1 percent bounds remain unchanged.
The measured paired step proposes VR2 at its endpoint and VR3 at 0.45282399331238754.
Its linear prediction is inside all seven bounds; native validation remains pending.
The tool session interrupted native VCO1 C-3 validation after the proposed C-4 passed.
No simulator failure was recorded; the unchanged procedure resumes from complete caches.
The first paired candidate passes every guard but misses C-1 at -2.057938 cents.
Its other Cs are +0.819072, +1.730437 and -0.895789 cents; all three halvings pass.
The inherited measured iteration continues; the original two-hour deadline is unchanged.
At 21:55 UTC I stopped under the two-hour rule, with the VCO1 four-C adjustment unresolved.
The second measured step proposes VR2 = 0.03423242149996813 and VR3 = 0.482733340726496.
Its first native pitch note was unfinished; no result or new factory positions are accepted.
The confirming pass and all 32 scale checks were not reached; 7-4 remains not run as directed.
The ignored test was interrupted by SIGTERM (Cargo 101), not a new guard or simulator failure.
The debug workspace has 163 passed and 1 ignored; the two named patch tests above were not run because of their load guard.
Formatting and workspace Clippy pass; all source files remain unchanged since 3a54846.
Resumption commits run from f67af64 through acf6da4; 95bd5de records the native miss and 6c0ef58 the second proposal.

The lead clarified that a closing measured iteration does not trigger the two-hour failure rule.
The second proposal resumes as candidate 1 of at most 4 further native VCO1 candidates.
New candidates at or within 0.02 of a trim endpoint stop before measurement; the count survives restarts.
The trim path and D37 comparison are in calibration.md and calibration-2-bounded-evidence.json.
D37 labels 0.1694 as VR1 and 0.1914 as VR2; its lowest 32-foot C was +10.408412 cents.
The bounded-run debug workspace passes 165 tests, with 1 ignored and the same 2 patch tests not run because of their load guard.
The second proposal completes all four native Cs within 2 cents; the three half constraints remain pending at this checkpoint.
VCO1 meets all four Cs and all three halvings on the first of four allowed further candidates.
Its largest pitch error is +1.817955 cents; VR2 is 0.03423242149996813 and VR3 is 0.482733340726496.
Every trim is farther than 0.02 from an endpoint; VCO2 and the unchanged whole pass continue before adoption.
Both VCOs and all three halvings pass after two whole passes from midpoints; the second pass moves no screw.
VCO2 needs no new joint proposal. The 32 scale checks now run; 7-4 remains not run as directed.
The lead requested a pause for another project to hold daw-timing.lock exclusively; no native run was active, and the wait does not count against the limits.
All 32 scale checks complete steadily: 31 are inside 10 cents; the lowest 32-foot C is +10.462517 cents, versus D37 +10.408412.
D37 treats that as a finding; no other scale enters the adjustment solve and no claim of insufficient travel is made.
Trims::FACTORY now stores the verified pitch positions, preserving the historical filter trims; 7-4 remains not run.
The obsolete compiled stored-Factory check was replaced for recompilation after native derivation passed; the adopted-build test awaits lock free.
During the requested pause, the lock-free retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs test fails on old deck hashes after the Factory update.
Patch code, guard and evidence are untouched; regeneration of that separate evidence belongs to the lead.

The lead released the timing lock after the SY-1 grid finished at 21:34:55; the requested pause is excluded from the limits.
The adopted-Factory ignored test resumes once from the retained caches; the lead now also excludes the stale retained-deck test from the workspace run.
The adopted-build native readings pass all four stored VCO1 Cs; VCO2 and the complete ignored-test result remain pending at this checkpoint.
The adopted Factory meets all eight native pitch targets and three halvings, with largest pitch error +1.816873 cents; the same ignored test continues through stored scale checks.
The single adopted-Factory ignored test passes: 1 passed, 12 filtered out, exit 0, in 12635.21 seconds on the Linux workstation.
Its output is: Factory adjustment re-derivation passed on the Linux workstation: Trims { keyboard_ratio: 0.5, keyboard_null: 0.482733340726496, one_pitch: 0.16177672336273563, one_null: 0.03423242149996813, two_pitch: 0.045931389071339764, two_null: 0.0853540621061285, high_pass_cutoff: 0.5, low_pass_cutoff: 0.5, eg1_null: 0.5, sample_hold_null: 0.5, modulation_vca: 0.5, noise: 0.5, esp_null: 0.5, esp_frequency: 0.5 }.
All 32 stored scale readings are steady: 31 inside 10 cents; the lowest 32-foot C is +10.460658 cents; 7-4 remains not run.
The final debug workspace check passes 164 tests, with 1 ignored, 3 filtered out and exit 0; every later test binary and both doc-test binaries run.
cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool and every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start are not run because of the load guard, as directed.
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs is not run as directed; the lead regenerates its stale deck hashes after D49 and D55.
Formatting and workspace Clippy with all targets and warnings denied pass on 522af7f; the Rust sources and Cargo files remain unchanged since that check.
Commits 25d79fa and 8fdbf19 record resumption; 92d89a2 and 6d702c5 confirm stored targets and the complete ignored test; this final commit records the workspace result.
For the circuit-plugin skill, closing measured iterations are progress; count failures separately from native candidates and travel limits.
