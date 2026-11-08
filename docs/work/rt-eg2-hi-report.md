Stopped at the CPU slice on 2026-11-08, on branch w/rt-eg2-hi. This is not an accepted complete HI envelope. No larger slice or alternative method was adopted.

The C40/IC22 precursor in crates/ms20/src/hi/eg2.rs retains the nonlinear attack, shared-node decay and release channels, the loaded sustain divider and data from ms20-circuit. It uses plugin-kit's MOS equations and a
dedicated four-node solve, with exponential midpoint integration and counted, fatal iteration caps. The hold latch, C43 pulse memory and comparator are supplied at its gate boundary; their cost is absent. Junction charge
and output-amplifier dynamics are omitted.

On omarchy's Ryzen 7 7800X3D, five paced release runs per case, debug = 1, 256 frames at 48 kHz, gave median means of 0.446950, 0.534884, 0.369666, 0.347845 and 0.386814 us/sample for minimum, diagnostic B, middle,
maximum and fast retriggers. That is 2.32 to 3.57 times the entire 0.15 us EG2 slice. The worst block was 2.510878 ms; the worst supplied-edge block was 0.192610 ms. Every run held the timing lock exclusively, at nice 19
and idle I/O priority. Uptime and all 25 runs are recorded in docs/realtime/cost.md and its CSV. No timed solve capped. Model development stopped at that first paced result.

Diagnostic B's full 36 s ngspice run, with its analog gates supplied, gave 0.988083 mV maximum VCA error and 20.460480 mV maximum reverse error. The latter misses 1 mV; its latch snap straddles 23.409 us between accepted
knots on the original 100 us maximum-step bench. Interpolating those analog gate voltages cannot certify a switching edge. The largest relative VCA crossing-time difference was 0.013435 percent. Named tests bound these
figures, rms errors, finite complete reference vectors, missing tools and capped solves. The complete event generator and individual-control ngspice matrix remain unbuilt. Details and reproduction commands are in
docs/realtime/fidelity.md.

An integrated channel law or a prepared current/time-coordinate table could replace repeated solves, but needs a new fidelity and cost measurement. The direct method needs at least 3.57 times the speed before adding the
missing logic. Raising the slice to 0.54 us would cover only this precursor's median cost. Formatting, workspace clippy and the new ngspice-required EG2 tests pass. The workspace run fails in the unchanged manual-patch
evidence test, retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs: stored hash 240d4b35... differs from e3adf0d6... . This is outside my scope. Commits a5504f6, 02f2026 and 8e2270c contain the
precursor, measurement, comparison and tables. This report is committed separately. This CV-only precursor produced no audio; the listening page was not changed.

The lead resumed the task on 2026-11-08, restarting the stop rule and setting 0.3 us as the reporting ceiling. The original 2.510878 ms was diagnostic B/run 4, without an edge; its block ordinal and CPU clock were not
logged. The committed replay found zero allocations and repeatable work, supporting a machine delay without proving the historical scheduler event.

RateTiming now solves every eight samples, with cubic interpolation, third-order exponential integration and event restarts. Diagnostic B gives 0.986943 mV VCA error and 0.013457 percent relative crossing-time error,
with zero caps and unchanged ceilings. The reverse edge comparison still misses at 20.461468 mV. Paced median costs are 0.051553 to 0.078959 us/sample; the worst block is 77.060 us.

The remaining Q22/C43, hold-latch and Q21/C41 circuit on the shared live engine costs 1.522396 us/sample at a sixteen-sample tick, with C40 supplied free. HOLD middle/run 1/block 0 costs 12.757252 ms wall and 12.712302
ms CPU: zero allocations, 271 steps and 1,663 iterations. Retrying one coarse tick in 256 substeps causes this model burst. Blocks without retries also exceed 0.3 us. Fast retriggers return a cap error at run 1/block
2/sample 752.

Development stopped at that cost, before full coupling, event localisation or the control matrix. The timing reduction succeeds; this event-circuit method fails. A compact hybrid/integrated event model or circuit-derived
maps need a separate attempt. Detailed evidence and reproduction commands are in docs/realtime/cost.md and fidelity.md. No larger slice or reference change was adopted.

Formatting, workspace clippy and ngspice-required workspace tests pass: 189 passed, one existing ignored calibration test and three authorised skips. The skips are
retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs, every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start, and
cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool. No other test was excluded.

Continuation commits are 90cb68d for the audit and 9e907ba for the contour model, event-circuit candidate, tests and measurements. This appended report and the updated tables are committed separately. The complete HI
envelope remains unaccepted; no audio was rendered.
