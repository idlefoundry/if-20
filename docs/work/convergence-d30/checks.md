# D30 checks

Checks ran on the Linux workstation in debug at nice 19 under `ionice -c3`, with
`CARGO_BUILD_JOBS=4`, `CARGO_TARGET_DIR=$PWD/target/convergence`, offline
Cargo and `REQUIRE_NGSPICE=1` for tests. Each simulator inherits the test
process's `ulimit -t 120`; the voice runner also supplies its own 120 CPU s
wrapper, and the kit retains the machine-wide slots and timing lock.

| Check | Exit status | Result | Output |
|---|---|---|---|
| `cargo test --offline -p ms20-lab --test devices htv_photocoupler_retained_light_and_memory_assumptions -- --exact --nocapture`, before | 0 | Passes the original lit, dark and 20 ms memory targets. | [Before log](device-before.log). |
| Same photocoupler test, after | 0 | Passes unchanged targets and tolerances. | [After log](device-after.log). |
| `cargo test --offline --workspace` | 101 | 84 pass; the voice gate rejects photocoupler-light startup warnings. All 25 device tests pass. | [Workspace log](workspace-tests.log). |
| `cargo fmt --all -- --check` | 0 | Passes. | [Format log](format.log). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | 0 | Passes. | [Clippy log](clippy.log). |

The required workspace run repeats C through
`typed_voice_joins_and_runs_five_ms_after_previous_note_release`. It reaches
25.010 ms, reports 5.623460 analysis CPU seconds and 13948 accepted points,
and rejects the same startup warning sequence. Its complete saved vectors
match the diagnostic C vectors exactly. The [production gate log](production-gate.log)
records that repetition; its retained rawfile is at the path named by the
workspace test output. This repetition is a required check, not a new solver
setting or convergence experiment.

The existing `measurement_guards_reject_nonfinite_missing_and_short_results`
device test, voice validation tests and voltage-at-time tests enforce
finite, complete inputs. No test target, tolerance, warning filter or
initial-state rule was modified to make these checks pass.
