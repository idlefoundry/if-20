# Block-chain study records

The worker's source and report live on `w/block-chain`. All runs here use the Linux workstation's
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

The study stopped at 2026-10-07 22:11:09 UTC after default L1, single-VCO L1 and
single-VCO L3 filters collapsed without an identified cause. The driver had already
advanced to its next prescribed pair before the worker saw the third result. L3q
completed with a collapse and L3h was cancelled by exact own PIDs after a separate
command-line check. Its record has no final counters or reached-time claim.
L3e, L5 and L6 filters and every output rung were not run. `study.json` remains stopped,
and no incomplete chain qualifies a reference or supplies a WAV.

`summarise.py` regenerates the current section of `docs/circuit/convergence.md` from
these compact records, preserving both earlier whole-voice studies as history. It
starts no simulations. `reanalysis.log` confirms both whole runs were reused.
`CHECKS.md` identifies the enforcing tests and final debug results. The initial failed
workspace log is kept separately as `workspace-tests-initial.log`.
