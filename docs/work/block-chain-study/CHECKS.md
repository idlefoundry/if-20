# Debug verification, 2026-10-07

All commands used the worker's `target/block-chain`, `CARGO_BUILD_JOBS=4`, nice 19
and `ionice -c3`. Cargo was offline. No simulator test silently skipped ngspice.

`cargo fmt --all -- --check` passed; `fmt.log` is empty on success.
`cargo clippy --offline --workspace --all-targets -- -D warnings` passed; see `clippy.log`.
`REQUIRE_NGSPICE=1 cargo test --offline --workspace` passed; see `workspace-tests.log`.
There are 154 passing tests and one pre-existing ignored test,
`factory_adjustments_are_rederived_and_match_stored_trims`, which reruns the full
factory calibration. No changed trim or part requires that long rederivation here.

The seven new tests in `crates/ms20-lab/tests/block_chain.rs` all ran:

- `replay_retains_every_native_knot_at_round_trip_precision_and_rejects_bad_input`
  retains every point and rejects NaN, short, missing, nonmonotonic and complex data.
- `groups_keep_reciprocal_connections_and_each_drawn_passive_load` checks thirteen
  sections exactly once, D28 key sources, cut loads and missing-parent rejection.
- `group_transient_gate_rejects_nan_short_missing_tool_coarse_and_wrong_rails`
  enforces finite full coverage, maximum step, saved nodes, rails and tool presence.
- `group_comparisons_enforce_every_d40_target_and_reject_nan_short_and_missing_measures`
  enforces the period, envelope time, harmonic and residual budgets and bad-input gates.
- `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes` runs all four
  groups for 2 ms, confirms bit-identical cache plots and rejects deck, log and raw corruption.
- `translated_group_readiness_matches_the_public_d28_gate_in_absolute_time`
  matches the public readiness gate's absolute release and oscillator times.
- `invalid_control_times_and_overflowing_harmonic_errors_never_qualify_preview`
  rejects unresolved attack times and overflowing harmonic differences.

The recording suite's 15 tests, including exact regeneration, pass. The first full
workspace attempt changed only measurement-helper visibility, but that altered the
source-provenance commit and failed exact regeneration. The worker removed the visibility
change from its own first commit and used the original public measurement entry points.
`workspace-tests-initial.log` preserves the failure; the final log proves the correction.
The existing measurement calculations and recording data are unchanged.

These checks prove the runner and its gates. They do not supply the missing filter
baseline, final-output comparison or note WAV; those gaps remain explicit in the report.
