On 2026-11-04 on the Linux workstation, branch w/filter-time started at w/korg35-devices commit 3dab04c.
The single L3q experiment held every replay's own initial value for 20 ms and extended the run to 0.32 s.
It still collapsed at 125.03 ms, naming j2sk94-instance j_hp_ic9_q4, rather than the circuit prediction of 145.03 ms.
This meets the clock prediction: the original replay had reached only 105.03 ms when the solver failed.
The raw endpoint is exactly the prior endpoint, 0.12502999999999997 s; all 568,385 saved points are finite.
The result identifies clock dependence; the precise floating-point mechanism remains unproved.

The original executable SHA-256 is 41b6272552460ab292adb3203ff5ecc4c158bdbfd4520faee7f4c100eac33a2e.
The shifted executable SHA-256 is f01570620a3b10bb955c6588f9532ee79904cf97e5cbf124021950d2fe028e7a.
Preparation checked every replay value and all other fixture bytes; cards, trims, grids and solver settings are unchanged.
Ngspice reported 424.730 s of Total analysis time; end-to-end wall time including slot admission was 602.927 s.
The former is the counter previously called CPU time; independent process CPU was not captured, and OpenMP builds use wall timing according to manual section 12.10.2.
The full log, hashes, raw summary, preparation script and commands are in docs/work/filter-time-evidence/.

The cached manual's SHA-256 is 15a08f05e9551555989b3d7ce2d8a83bb826d62ee34168803d056009c57a3619.
Sections 11.1.4, 11.3.10, 12.12 and 13.7 document step ceilings, output controls and an alternative error estimator, but no direct minimum-step or clock-precision control was found.
I propose an ngspice fix that recognizes breakpoints within representable clock spacing and ensures positive time increments advance the clock, keeping this rung's ceiling and tolerances.
This proposal needs a separate investigation and validation; no optional cure run was made.

Fmt, clippy with warnings denied, the debug workspace tests and the experiment's unit tests pass; checks.json holds their commands, totals and log hashes.
The tests used REQUIRE_NGSPICE=1 and MS20_CHAIN_SHARE_SLOTS=1, with four build jobs at nice 19 and idle I/O priority.
I skipped every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start as briefed.
I skipped retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs as briefed.
I skipped cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool as briefed.

Commit 7968e5c prepares the shifted fixture; da70307 records the clock-following collapse and its full log.
This report commit records the manual findings, clarified timing counter and completed checks; nothing was pushed or merged.

For the circuit-plugin skill: label ngspice's timing counters explicitly and meter process CPU separately, because OpenMP builds can report wall time.
