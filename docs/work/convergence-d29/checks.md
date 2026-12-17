# D29 checks

All checks ran offline in debug on the Linux workstation, at nice 19 under `ionice -c3`,
with `CARGO_BUILD_JOBS=4`, `CARGO_TARGET_DIR=$PWD/target/convergence`, and
`REQUIRE_NGSPICE=1` for tests. No note or convergence experiment was started
after the gate failed; the required workspace check repeats the gate.

| Check | Exit status | Result | Output |
|---|---|---|---|
| `cargo test --offline -p ms20-lab --test voice --test isolate -- --nocapture` | 101 | Fourteen pass; the moved gate fails at VCO1 Q5. | [Gate-test log](gate-tests.log). |
| `cargo test --offline --workspace` | 101 | 84 pass; the same gate fails at Q5. | [Workspace log](workspace-tests.log). |
| `cargo fmt --all -- --check` | 0 | Passes. | [Format log](format.log). |
| `cargo clippy --offline --workspace --all-targets -- -D warnings` | 0 | Passes. | [Clippy log](clippy.log). |

`plain_voice_contains_exactly_the_twelve_sections_and_modulation_vca`
enforces the exact D29 list. `cable_reachability_adds_connected_modules_transitively_without_rail_connections`
enforces a disconnected pair's exclusion, reverse-ordered transitive
connections, no duplicate sections, and rejection of a supply cable.
`voice_is_typed_once_and_has_only_the_drawn_normals_and_loads` checks the
modulation VCA load, omitted auxiliary parts and absence of a noise fixture.
The existing measurement tests reject NaN, short vectors, missing nodes and
uncovered measurement times, and enforce D28's post-release startup windows.
