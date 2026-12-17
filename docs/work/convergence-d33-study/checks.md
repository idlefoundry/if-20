# Required debug checks

These checks ran on the Linux workstation at nice 19 under ionice class 3, with
CARGO_BUILD_JOBS=4 and CARGO_TARGET_DIR=$PWD/target/convergence.
Workspace tests used REQUIRE_NGSPICE=1 and an inherited 120 CPU s limit.
Device runs used MS20_DEVICES_CACHE=$PWD/target/convergence/d32-devices;
cache keys include the complete deck, analyses, machine and ngspice version.
All simulator processes used the kit's shared slots and timing lock.
Cargo was offline. No tool was missing and no test was skipped.

| Check | Result | Output |
|---|---|---|
| `cargo test --offline --workspace` | Exit 0; all 107 tests pass, including thirteen convergence tests and all 31 device tests. | [Workspace log](workspace-tests.log). |
| `cargo fmt --all -- --check` | Exit 0. | [Format log](format.log). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | Exit 0. | [Clippy log](clippy.log). |

`rejected_fraction_uses_all_attempts_and_rejects_missing_or_invalid_counts`
checks the JFET task's 87484 / (450221 + 87484) fraction and rejects
NaN, missing counts, insufficient accepted counts, negative or fractional counts.
`a_completed_rung_can_be_measured_despite_a_failed_start_guard` proves that
a completed trace remains measurable after its start guard fails and is
excluded from both reference and preview selection.
`a_cpu_limited_rung_requires_cpu_and_exit_evidence_and_no_simulator_error`
requires signal-exit and CPU-exhaustion evidence and rejects simulator errors.

`study_cases_keep_the_connected_voice_and_d28_start` checks all three panels,
the thirteen connected sections and D28's held start.
`harmonic_measurement_recovers_ten_independent_known_levels` measures ten
known amplitudes. `period_alignment_removes_frequency_and_phase_but_preserves_amplitude_error`
checks alignment with a known 1 percent level error.
`output_period_is_measured_independently_through_dc_drift` recovers a known
period within 5 ppm and rejects silent, short and NaN inputs.
`comparisons_enforce_each_target_and_reject_invalid_measures` enforces every
period, envelope, harmonic and residual target, including the independent
driven output period. `convergence_measurements_reject_nan_short_missing_and_invalid_inputs`
rejects incomplete or invalid measurement inputs and solver settings.
The unchanged voice tests enforce D28's settling guards and D31's strict
homotopy log gate, including singular-matrix and missing-completion mutations.
`output_spectrum_recovers_a_resonant_line_independently_of_the_drive`
recovers a synthetic 805.271 Hz resonant output independently of its
551.731 Hz driving oscillator, through harmonics and slow DC drift.
`collapse_classification_keeps_other_errors_fatal_and_checks_the_abort`
accepts a single recorded collapse with its abort and completed homotopy,
but rejects missing aborts, duplicated collapse lines, singular matrices, extra errors,
NaN and missing completion. The strict note gate still rejects the collapse.
`choice_excludes_baseline_self_comparison_and_requires_every_case_guard`
excludes L3q's self-comparison and requires the targets and start guards
in every case of an independent candidate.
No target, part, card, trim or guard was changed by this continuation.

`initial_timepoint_collapse_is_a_failed_rung_with_exact_zero_point_accounting`
uses the recorded L6 bright log. It enforces the exact failed homotopy,
zero data rows and consequential write diagnostics, rejects missing markers,
additional errors, singular matrices and NaN, and checks zero accepted and
positive integer rejected counts. The strict note gate rejects this log.
This correction changed the study recorder after its first interruption;
the original interruption record is retained, and the transient was not rerun.
