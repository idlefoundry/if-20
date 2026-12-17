# Required debug checks

The final checks ran on the Linux workstation from this worktree, at nice 19 under
`ionice -c3`, with `CARGO_BUILD_JOBS=4` and the worktree's own
`CARGO_TARGET_DIR="$PWD/target/convergence-3"`. Cargo used only cached dependencies.
The source and refreshed patch fixture checked here are committed in `244c07d`.

```sh
CARGO_TARGET_DIR="$PWD/target/convergence-3" CARGO_BUILD_JOBS=4 ionice -c3 cargo fmt --all -- --check
CARGO_TARGET_DIR="$PWD/target/convergence-3" CARGO_BUILD_JOBS=4 ionice -c3 cargo clippy --offline --workspace --all-targets -- -D warnings
CARGO_TARGET_DIR="$PWD/target/convergence-3" CARGO_BUILD_JOBS=4 REQUIRE_NGSPICE=1 ionice -c3 cargo test --offline --workspace
```

All three commands exited 0. [The workspace log](workspace-tests.log) records
149 passed, zero failed and one ignored test. The existing ignored test,
`factory_adjustments_are_rederived_and_match_stored_trims`, reruns the slow full
manual calibration; trims are outside this task. No test skipped for a missing
simulator. [Clippy](clippy.log) passed, and [fmt](fmt.log) produced no output.

The first full check found one stale fixture assertion: its retained gate
hashes described the earlier decks without cshunt. All fourteen newly simulated
25 ms patch gates passed. Their verified cache records were collected into
[patch-gates](patch-gates/results.json), and the retained-record test now uses
that evidence with its original assertions. Collection did not start another
simulation. [The earlier check log](workspace-tests-stale-fixture.log) preserves
the diagnosed failure; the final full check above passed.

`every_voice_patch_and_section_deck_has_the_same_board_parasitic` enforces the
single common option across the note, patch, section, calibration and study
builders, and its absence from the device library.
`transported_study_rejects_a_different_recorded_machine` enforces the declared
machine requirement for transported study records. The existing convergence,
native-cycle, collapse, accounting and fail-closed choice tests all passed.

The standalone study helpers also compile offline against these debug libraries
with `rustc -D warnings`. These helpers transport and reanalyse the experiment;
their retained simulations and unavailable measurements are results, not test
passes or solver proofs.
