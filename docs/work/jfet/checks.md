# JFET qualification checks

All checks run on the Linux workstation on 2026-10-07 at nice 19, under `ionice -c3`.
Cargo uses offline mode, `CARGO_BUILD_JOBS=4` and this worktree's own
`CARGO_TARGET_DIR=~/Code/ms20-circuit-w-jfet/target`.
The simulator is ngspice 47, started through the kit or `scripts/ngspice.sh`.

`REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test devices j2sk30 -- --nocapture`
passes all eight 2SK30A tests; `device-check.log` retains their measurements.
`MS20_DEVICES_CACHE` names `target/jfet-devices`, keyed by the complete
generated netlist, analyses, simulator version and machine.

`REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast -- --test-threads=1`
passes all 102 tests, with no failure, ignored test or missing simulator.
The sequential test setting limits this worker's concurrent simulations.
The result is retained in `workspace-tests.log`.

`cargo fmt --all -- --check` passes; `format.log` is empty on success.
`cargo clippy --workspace --all-targets -- -D warnings` passes; its result
is retained in `clippy.log`. Both check the revised production code and tests.

`j2sk30ao_reverse_gate_leakage_limit` and
`j2sk30agr_reverse_gate_leakage_limit` enforce the independent 1 nA ceiling.
`j2sk30ao_terminal_ohmic_assumptions` and
`j2sk30agr_terminal_ohmic_assumptions` measure each 1 ohm terminal drop.
`j2sk30ao_forward_gate_assumption` and
`j2sk30agr_forward_gate_assumption` check the generic law at 1 mA.
The existing two rank, admittance and capacitance tests retain their targets.

`voice_validation_rejects_nan_short_missing_coarse_and_wrong_rails` enforces
the finite full-run and rail guards used by the retained L2 reader.
`voice_runner_fails_on_missing_ngspice` enforces the missing-tool rejection.
`voice_homotopy_gate_accepts_only_ordered_completed_stages` and the two
related rejection tests enforce the exact log policy.
`startup_requires_ten_cycles_within_point_one_percent_and_rejects_invalid_ramps`,
`both_envelopes_must_settle_before_the_second_key_press` and
`hold_voltage_measurement_requires_finite_complete_coverage` enforce the
startup measures used in `l2-after/validation.json`.

The historical failed decks are diagnostic evidence, not passing tests.
They are reported as failures despite ngspice's zero exit status. Native
files were read through finite-vector and coverage checks; no failed trace
is used as an accepted convergence or reference measurement.
