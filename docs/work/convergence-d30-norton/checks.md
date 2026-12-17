# Required D30 Norton checks

Checks ran on the Linux workstation in debug at nice 19 under ionice class 3, with
`CARGO_BUILD_JOBS=4`, `CARGO_TARGET_DIR="$PWD/target/convergence"`, offline
Cargo and `REQUIRE_NGSPICE=1` for tests. Each simulator inherits the test
process's `ulimit -t 120`; the voice runner also supplies its own 120 CPU s
wrapper. The kit owns the machine-wide slots and shared timing lock.

| Check | Exit status | Result | Output |
|---|---|---|---|
| `cargo test --offline -p ms20-lab --test devices htv_photocoupler_retained_light_and_memory_assumptions -- --exact --nocapture` | 0 | Passes unchanged lit, dark and 20 ms targets. | [Device log](device-after.log). |
| `cargo test --offline --workspace` | 101 | 84 pass; the voice gate rejects the three remaining startup warnings. All 25 device tests pass. | [Workspace log](workspace-tests.log). |
| `cargo fmt --all -- --check` | 0 | Passes. | [Format log](format.log). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | 0 | Passes. | [Clippy log](clippy.log). |

The required workspace check repeats C through
`typed_voice_joins_and_runs_five_ms_after_previous_note_release`. It reaches
25.010 ms, reports 5.42388 analysis CPU seconds and 13947 accepted points,
and rejects exactly the same three startup warnings. The earlier
singular-matrix warning is absent. The [production gate log](production-gate.log)
records this required repetition; the exact deck, rawfile and CPU wrapper
remain locally at `/tmp/.tmpGLLjak`, also named in the workspace output.
This is a required check, not another solver setting or convergence experiment.

The unchanged `measurement_guards_reject_nonfinite_missing_and_short_results`
device test, voice validation tests and voltage-at-time tests enforce
finite, complete inputs. No test target, tolerance, warning filter or
initial-state rule was modified to make these checks pass.
