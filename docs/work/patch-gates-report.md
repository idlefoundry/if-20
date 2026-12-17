Completed on w/patch-gates, on the Linux workstation, 2026-11-08, from main at c3cd57b.
Evidence commit 92d58b9 regenerates all fourteen manual gates through the lab's
patch-gates command. Check-log commit ac0fbb1 retains the build, gate run,
formatting, Clippy, patch-test and debug workspace logs beside this report.

All fourteen gates completed at 25 ms with the D28 start, ngspice 47 and the
unchanged provisional settings. No gate failed and there are no new findings.
The runs used 110.08254 analysis CPU seconds and 163.838649093 wall seconds.
Every settings record names Linux workstation; each deck and log is retained in
patches-gates, with its current deck hash and the regenerated results.json.
No part, card, trim, solver setting, tolerance or gate condition was changed.

The twelve patch tests passed, including every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start,
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs,
and cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool.
The fresh native runs were imported into the worker's separate cache and
revalidated by those tests, including their corruption and missing-tool guards.
Formatting and Clippy with warnings denied passed. REQUIRE_NGSPICE=1 debug
cargo test --workspace --no-fail-fast passed: 176 passed, zero failed, and one
existing slow calibration test ignored. Nothing was excluded from the command.
All heavy work ran at nice 19 under ionice -c3, with four Cargo build jobs.
These short convergence gates do not establish reference accuracy or readiness;
the UFO's held-note settling limitation recorded in D43 remains applicable.
