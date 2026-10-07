# Block-chain study records

The worker's source and report live on `w/block-chain`. All runs here use omarchy's
ngspice 47 through plugin-kit-spice, at nice 19 and idle I/O priority. Builds use
`CARGO_TARGET_DIR="$PWD/target/block-chain"` and `CARGO_BUILD_JOBS=4`, offline.

`cache/` retains the exact dense decks, native raw plots and run records locally.
`<group>-study.json` checkpoints each group's prescribed ladder. Named run directories
retain compact records and the simulator logs. The L1 comparison is in `study.json`.
No partially completed run or failed start guard qualifies a reference or preview.

The commands are `block-chain-l1`, `block-chain-study`, `block-chain-group-study
<control|oscillators|filters|output>` and `block-chain-whole-l1`, each followed by this
absolute output directory. The group command keeps its L1 upstream traces fixed and
runs at most two rungs concurrently, through the same four machine-wide slots.
The cache prevents duplicate simulations of identical decks and inputs.

The initial workspace check failed only because the new readiness helper visibility
changed the provenance commit of `measurements.rs`. That visibility change was removed
from the worker's first commit. `recordings-check.log` confirms all 15 recording tests,
including exact regeneration, pass with the original measurement provenance. The new
`translated_group_readiness_matches_the_public_d28_gate_in_absolute_time` test checks
that using the public entry points preserves the D28 times. The recording files and
measurement calculations were not changed.
