# Checks at the blocked gate

All checks use this worktree's `target/convergence`, `CARGO_BUILD_JOBS=4`,
nice 19 inherited from the worker session, and `ionice -c3`. Cargo is offline;
no download was made. The builds and tests are in debug.

`cargo fmt --all -- --check` passes.

`cargo clippy --offline --workspace --all-targets -- -D warnings` passes.

`REQUIRE_NGSPICE=1 cargo test --offline --workspace --no-fail-fast` exits 101.
There are 77 passing tests and one failing test,
`typed_voice_joins_and_runs_five_ms`. The auxiliary sections' isolated 5 ms
tests and `htv_photocoupler_retained_light_and_memory_assumptions` pass;
they do not establish that the optical model works in the joined voice.
The new assertions in `voice_is_typed_once_and_has_only_the_drawn_normals_and_loads`
pass and check that all four auxiliary sections are emitted, the modulation
VCA's control resistor is present, and the absent-white source is removed.

The tests' caches were explicitly placed under this worktree's
`target/convergence/{power,aux,filters,pitch,device}-runs` with the respective
`MS20_*_CACHE` variables. The [complete test log](workspace-tests.log)
records every named test and the simulator's failure.
