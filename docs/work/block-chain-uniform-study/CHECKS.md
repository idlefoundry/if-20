# Enforced checks

The debug checks use this branch's target directory, four Cargo jobs, nice 19 and
idle I/O priority, with offline dependencies and ngspice required. `fmt.log`,
`clippy.log` and `tests.log` retain `cargo fmt --all -- --check`,
`cargo clippy --offline --workspace --all-targets -- -D warnings` and
`REQUIRE_NGSPICE=1 cargo test --offline --workspace`.

The block_chain integration suite has twelve tests. The new named tests are
`uniform_replay_integrates_irregular_native_traces_without_tiny_breakpoints`,
`linear_base_current_and_actual_input_fixtures_keep_the_drawn_feedback_paths`,
`local_pitch_cut_gate_rejects_excess_bias_nan_short_and_missing_nodes` and
`local_envelope_cut_gate_scores_its_own_node_and_enforces_point_one_percent`.
They enforce native time-weighted integration, uniform knots, subnanosecond pulse
area retention, fixture feedback paths, the 55.159 nA load derivation, circuit
sensitivity and each local envelope's own node and timing budget. Invalid vectors,
NaN, missing nodes and bad rates fail. The existing group gate rejects a missing
ngspice tool, incomplete traces, wrong rails and overly coarse solver steps; the
cache test corrupts tool, log, vectors and hashes and requires rejection.
The same cache test proves that inherited CPU limits preserve the native vectors,
reuses complete capped caches, refuses a numerical failure or unchanged lead-terminated
run, verifies separate 100 kHz control and 1 MHz audio knot counts, and permits an explicitly
identified execution-limit failure under a new identity. It also validates the
recorded-source reader, rejects missing tools,
changed archived decks, invalid logs and incomplete raw plots, and never reruns them.

The module test `refining_one_replay_cut_leaves_other_rate_unchanged` enforces
100/200 kHz control and 1/2 MHz audio defaults and refinement of only one cut.
The module test
`third_unexplained_experiment_blocks_launch_and_cached_failure_is_not_counted_twice`
enforces the three-failure launch block and deduplicates failed cache inspections
across phase names, including evidence produced by an already-running old driver.
It also deduplicates an identical local comparison across phase names.
All four groups and five local input fixtures are exercised in short native runs
by `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`; these
short runs prove construction and gates, not a held note or a local cut's accuracy.

The integration test
`provisional_d47_applies_only_to_vco_residuals_with_other_budgets_unchanged`
enforces the provisional -55 dB target for oscillator, filter and output audio,
retains -60 dB for non-VCO outputs, and rejects a harmonic error above 0.1 dB.

The workspace has 161 passing tests and one pre-existing ignored full factory
calibration rederivation test. Its name and reason are retained in tests.log.
