# D28 checks

All checks ran offline in debug on the Linux workstation, at nice 19 under `ionice -c3`,
with `CARGO_BUILD_JOBS=4`, `CARGO_TARGET_DIR=$PWD/target/convergence` and
`REQUIRE_NGSPICE=1` for tests. The study stopped after the gate failure;
the required workspace test repeats that gate without another solver setting.

| Check | Exit status | Result | Output |
|---|---|---|---|
| `cargo test --offline -p ms20-lab --test voice -- --nocapture` | 101 | Nine pass; the moved voice gate fails at sample-and-hold F1. | [Named-test log](gate-test.log). |
| `cargo test --offline --workspace` | 101 | 82 pass; the same moved voice gate fails at F1. | [Workspace log](workspace-tests.log). |
| `cargo fmt --all -- --check` | 0 | Passes. | [Format log](format.log). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | 0 | Passes. | [Clippy log](clippy.log). |

The new `hold_voltage_measurement_requires_finite_complete_coverage` test
enforces rejection of NaN, short vectors, missing nodes and uncovered times.
`both_envelopes_must_settle_before_the_second_key_press` enforces D28's
post-release envelope confirmation and VCO windows, and rejects invalid data.
The existing voice validator rejects non-finite, short, missing, coarse and
wrong-rail vectors. The moved gate retains its failed deck and rawfile,
rather than accepting the partial transient as a complete run or as audio.
