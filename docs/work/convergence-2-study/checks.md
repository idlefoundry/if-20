# Required debug checks on the final harness

All commands ran on the Linux workstation at nice 19 under `ionice -c3`, with
`CARGO_TARGET_DIR="$PWD/target/convergence-2"` and `CARGO_BUILD_JOBS=4`.
The checked source is commit `4383121`; later commits change only evidence and prose.

| Command | Result | Evidence |
| --- | --- | --- |
| `cargo fmt --all -- --check` | Exit 0. | `fmt.log` (empty on success). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | Exit 0. | `clippy.log`. |
| `REQUIRE_NGSPICE=1 cargo test --offline --workspace` | Exit 0. 120 pass, zero fail, one ignored. | `workspace-tests.log`. |

The ignored test is the existing `factory_adjustments_are_rederived_and_match_stored_trims`.
It redoes the slow factory calibration, which is outside this convergence task. No test
skips because ngspice is missing. The final run uses the worktree's own caches:
`MS20_DEVICES_CACHE`, `MS20_AUX_CACHE`, `MS20_PITCH_CACHE` and `MS20_FILTERS_CACHE`,
each under `target/convergence-2` with the corresponding `*-cache` directory name.

The new native-filter regression rejects a non-oscillating drift, NaN, short,
missing and unordered data and a short cycle window; it measures a known 500 Hz
signal within 1e-8 Hz. The envelope regression measures signed DC-offset attack,
decay and release, including a small overshoot, and rejects corrupt inputs.
The selection test rejects a baseline self-comparison and any failed case guard.
The note-default test refuses unset reference and preview selections before output.
The existing waveform, collapse, homotopy and accounting guard tests still pass.

An initial workspace run was deliberately stopped during queued ESP tests to correct
the harness; it is not counted as a workspace pass. A complete intermediate check
also remains separately retained. The final check above covers the final source.
