# Required debug checks

Checks ran on omarchy at nice 19 under ionice class 3, with
CARGO_BUILD_JOBS=4 and CARGO_TARGET_DIR=$PWD/target/convergence.
Workspace tests used REQUIRE_NGSPICE=1 and a 120 CPU s inherited limit.
Device tests reused MS20_DEVICES_CACHE=$PWD/target/convergence/d30-norton-device-after,
whose keys cover the unchanged complete deck, analyses, ngspice version
and machine, and revalidated every cached measurement. All simulator
processes use the kit's shared slots and timing lock. Cargo was offline;
no tool was missing or test skipped.

| Check | Exit status | Result | Output |
|---|---|---|---|
| `cargo test --offline --workspace` | 0 | All 94 tests pass, including all six convergence tests and all 15 voice tests. | [Workspace log](workspace-tests.log). |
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

The required gate test is validation of the unchanged default voice, not
a further study rung or remedy for the bright case's failed startup.
