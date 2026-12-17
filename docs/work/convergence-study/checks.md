# Required D31 checks

Checks run in debug on the Linux workstation at nice 19 under ionice class 3, with
CARGO_BUILD_JOBS=4, CARGO_TARGET_DIR=$PWD/target/convergence and offline
Cargo. REQUIRE_NGSPICE=1 is set for workspace and voice tests. The
workspace simulators inherit a 120 CPU s limit; the voice gate has its
own 120 CPU s wrapper. Every ngspice process goes through the kit's
slots and shared timing lock. Device results reuse the unchanged
Norton-card cache, revalidated by the device tests.

| Check | Exit status | Result | Output |
|---|---|---|---|
| `cargo test --offline -p ms20-lab --test voice` | 0 | All 15 tests pass, including both D31 log mutations and the physical gate. | [Voice log](../convergence-d31-note/voice-tests.log). |
| `cargo test --offline -p ms20-lab --test convergence` | 0 | All five measurement and target tests pass. | [Measurement log](measurement-tests.log). |
| `cargo test --offline --workspace` | 0 | All 93 tests pass, with ngspice required. | [Workspace log](workspace-tests.log). |
| `cargo fmt --all -- --check` | 0 | Passes. | [Format log](format.log). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | 0 | Passes. | [Clippy log](clippy.log). |

`voice_homotopy_gate_rejects_added_singular_matrix` rejects a real fallback
log with a singular-matrix warning appended.
`voice_homotopy_gate_rejects_missing_fallback_completion` rejects the same
log with its completion removed. The ordered-stage test checks every
completed path and rejects wrong order, other warnings, errors, timestep
failure, NaN and missing normal exit. Existing voice validation, startup
and hold-voltage tests retain finite and full-coverage checks.

`harmonic_measurement_recovers_ten_independent_known_levels` checks ten
known amplitudes. `period_alignment_removes_frequency_and_phase_but_preserves_amplitude_error`
checks a shifted, slightly detuned signal and a 1 percent amplitude error.
`comparisons_enforce_each_target_and_reject_invalid_measures` independently
changes each target and rejects NaN, missing and short measures.
`convergence_measurements_reject_nan_short_missing_and_invalid_inputs`
rejects invalid native vectors, sample arrays, periods and solver settings.
No test target, tolerance or finite-data rule was relaxed to pass.
