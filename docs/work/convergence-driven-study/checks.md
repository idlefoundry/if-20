# Required debug checks

Checks ran on the Linux workstation at nice 19 under ionice class 3, with
CARGO_BUILD_JOBS=4 and CARGO_TARGET_DIR=$PWD/target/convergence.
Workspace tests used REQUIRE_NGSPICE=1 and a 120 CPU s inherited limit.
Device tests reused MS20_DEVICES_CACHE=$PWD/target/convergence/d30-norton-device-after,
whose keys cover the unchanged complete deck, analyses, ngspice version
and machine, and revalidated every cached measurement. All simulator
processes use the kit's shared slots and timing lock. Cargo was offline;
no tool was missing or test skipped.

| Check | Exit status | Result | Output |
|---|---|---|---|
| `cargo test --offline --workspace` | 0 | All 96 tests pass, including all eight convergence tests and all 15 voice tests. | [Workspace log](workspace-tests.log). |
| `cargo fmt --all -- --check` | 0 | Passes. | [Format log](format.log). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | 0 | Passes. | [Clippy log](clippy.log). |

`output_period_is_measured_independently_through_dc_drift` recovers the
known output period within 5 ppm with an approximate filter frequency,
and rejects NaN, silent and short inputs. `study_cases_keep_the_connected_voice_and_d28_start`
enforces the driven panel settings, the thirteen sections and D28's start.
`comparisons_enforce_each_target_and_reject_invalid_measures` enforces
each target, including the driven output period, and rejects its omission
and NaN. The remaining convergence tests check ten known harmonic levels,
phase and period alignment retaining amplitude error, and finite and full
input coverage. The unchanged voice tests enforce the physical-start
period limits and envelope settling, plus the strict D31 log gate.
The singular-matrix mutation and missing-fallback-completion mutation pass.
No test limit, start condition or target was relaxed to pass.

The required gate test validates the unchanged default voice; it is not
a further study rung or a remedy for the driven case's timestep collapse.

`a_completed_rung_can_be_measured_despite_a_failed_start_guard` builds a
complete finite trace with pre-key oscillator jitter and valid output
measures. It proves the guard fails while measurement succeeds and that
both reference and preview selection still reject the rung.
`a_cpu_limited_rung_requires_cpu_and_exit_evidence_and_no_simulator_error`
accepts only a matching signal exit and measured CPU exhaustion; it
rejects NaN, low CPU, normal exit, timestep collapse, singular matrix,
other errors and unaccepted warnings. The real L2 failed run exits zero;
the existing log and short-trace gates reject it, as the record shows.
