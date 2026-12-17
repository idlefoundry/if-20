The task stopped with unresolved reset-solver caps on 2026-11-08, on the Linux workstation.
There is no completed HI keyboard/VCO path and no claim that its CPU slice is impossible.
Commit 222a82b retains the rejected reset subtotal and its fail-closed checks.
The subtotal reads the reset transistors, diode, divider, capacitor and ESR from typed data.
It reuses the existing HI reduction and Newton block; it is not another generic engine.
The keyboard, converters, cascodes, buffers, shapers and band-limiting are not implemented.
After fixing an initial-history defect, the 192 kHz reset still capped.
The finer fixed rate failed at internal step 135, both before and after junction limiting.
The 512-times-finer switching window failed at step 49, inside its first caller step.
That window was a fourth attempt, one beyond the three-experiment limit; I should have stopped before it.
The current implementation also reproduces a 192 kHz failure at step 836.
Each failure records one capped solve against zero required and permanently rejects output.
The cause is unresolved; regenerative stiffness is only a hypothesis.
The ngspice subtotal completes 40 ms and measures 538.678696544 Hz over its last 15 periods.
This is a reference-only statistic, not a fidelity measurement of the model.
The requested keyboard/scales, harmonic, PW, portamento and trigger matrix is unmeasured.
The 0.6 us average and 34 percent worst-block gates have no accepted measurement.
The release bench built, but its queued lock request was cancelled before the binary ran.
No usable audio was produced, so no listening comparison was published or verified.
The configured page is https://[local-host]:8443/; it was not checked for this task.
The evidence and missing measures are in docs/realtime/rt-vco-hi, cost.md and fidelity.md.
The proposed next task is a bounded reset-only investigation before integrating the pitch path.
A circuit-derived event/flow map is a possible method, with no demonstrated result yet.
No part, trim, device card, reference netlist, lead record, remote or other branch was changed.
Fmt and workspace clippy with all targets and -D warnings pass.
The required debug workspace run with ngspice required had 225 passes, two load refusals and one existing ignored test.
The refusals were native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes and every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start.
Both reported the load-24 gate; both passed exact targeted reruns after the load fell, covering all 227 non-ignored tests.
The original full command exited 101 and the targeted recheck exited 0; neither result is hidden.
This report, the tables and logs are committed separately from implementation commit 222a82b.
For the circuit-plugin skill: Count the initial failed candidate in the experiment tally.
