# The calibrated voice's convergence study

Every run is made on omarchy, at nice 19 under idle I/O priority, through the pinned
plugin-kit-spice runner and its four shared slots and shared timing lock. The runner's
own log is `runner.log`, the live study record is `study.json`, and each case and rung
has its own directory. Each run requests 300 ms under a 1,200 CPU-second limit.
Native rawfiles remain local and ignored; all text evidence is committed.

The corrected factory fixture and measured-node tests are in commit `cd0f83d`. The source parts,
device cards, factory trims, ideal rails and D28 timing are unchanged. `settings.json`
records the exact machine, simulator, setup, solver and source commit, the child CPU
and exit status, ngspice's statistics, rejected fraction and operating-point outcome.
`evaluation.json` records the D28 guards, the hold capacitor at 20 ms and the measures.
A collapse retains its exact diagnostic and available partial coverage separately.

Build with `CARGO_TARGET_DIR="$PWD/target/convergence-2" CARGO_BUILD_JOBS=4 ionice -c3
cargo build --offline -p ms20-lab --bin ms20-lab`, then run `ionice -c3
target/convergence-2/debug/ms20-lab convergence <absolute-output-directory>`.
Existing outputs are reused only if their complete deck and provenance match.
The same command reanalyses the retained plots without rerunning matching simulations.
`python3 docs/work/convergence-2-study/summarise.py` regenerates the current tables
and preserves the first study from commit `1db0644` as their history section.

The seven rungs cover the four requested cases. L3e (reltol 1e-4, trtol 1, maximum
step 0.25 us) is the baseline, never a selectable self-comparison. L5 (reltol 1e-5,
maximum step 0.5 us) is informational. A collapse is a result, and the planned grid
continues. No unplanned remedy or extra diagnostic follows a miss.

The initial self-oscillating fixture left the high-pass cutoff at 0, rather than
factory 7-4's 5. Its L0 and L1 runs are excluded, and its L3 run was deliberately
terminated by exact PID 240039 after reading that process's command line. The
other three L3 cases finish normally before the runner stops; their identical
decks can be reused. The excluded fixture is neither a convergence pass nor a
collapse result. Its records and the original launch log will be retained under
`excluded-open-high-pass/` when the runner has finished.

The first workspace check passed all 31 device tests before it was stopped during
the queued ESP suite to correct the harness. `workspace-tests-initial.log` keeps
that incomplete check. The required final check is separate and runs the corrected
source with ngspice required; no incomplete check is counted as a workspace pass.
