# Worker brief: the pitch adjustments on the block chain's oscillators

Written 2026-11-04 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`, the
last records of `docs/decisions.md` (D37, D41, D45 to D47), `docs/work/calibration.md` (the
first calibration brief, whose procedures still hold), `docs/circuit/calibration.md`,
`docs/work/calibration-report.md`, and on `w/block-chain` its `docs/circuit/block-chain.md`,
`docs/work/block-chain-continuation.md` and `docs/work/block-chain-report.md` first.

## The task and why

Calibration (deliverable 10) stopped at D41: at the loose settings the VCOs' periods jitter
0.12 to 0.35 % from cycle to cycle, so the start guard (0.1 %) rejected every adjustment note.
The block chain (D45) now runs the control group and the oscillator group on their own at tight
settings, and they pass: the 100 kHz control grid against 200 kHz at the oscillator rung L3,
periods within 19 ppm, harmonics within 0.02 dB, under D47. The pitch adjustments only need
those two groups, so they can be run there now.

1. **Procedures 7-3 and 7-2 as the first brief describes them** (keyboard halving with VR3 and
   the KBD CV screws; VCO1's and VCO2's high and low screws at 8 feet, the manual's order,
   repeated until nothing moves, D37's rule that 8 feet is adjusted and the other scales are
   checked), each note run as the block chain runs it: the control group at its proved setting,
   its trace on the 100 kHz grid, the oscillator group at L3. A trim in the keyboard changes the
   control group, so re-run that group whenever its trims change.
2. **Not 7-4.** The filter adjustments wait for the filter group, which the korg35-devices task
   is working on beside you; record them as not run.
3. **The start guard stays at 0.1 %.** If a note still fails it at L3, that is a finding:
   record the spread and stop.
4. **The constants:** update `Trims::FACTORY` with the solution, with the re-deriving test in
   the shape the first calibration left it (slow, `#[ignore]`, run once here, its output in the
   report), and the scale checks (step 7-2 e) tabulated in `docs/circuit/calibration.md`.

## Branch and machine

Work in your own checkout on a new branch from the unmerged block chain:
`git switch -c w/calibration-2 w/block-chain`. Use your own `CARGO_TARGET_DIR`
(`~/.cache/ms20-target-calibration-2`). Linux workstation only, through the kit's slots; it is heavily
loaded by other jobs, which the slots and the lock handle. Check `nice` first; run builds and
simulations so they sit at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4`. Another
worker (korg35-devices) simulates at the same time: share the slots, don't wait on each other.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), any part
value or device card, the solver rungs, the start guard, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download. Put proposals in your report.

## Done when

- 7-3 and 7-2 have run on the control and oscillator groups, their targets met within the
  manual's tolerances, `Trims::FACTORY` committed and the re-deriving test passed once; or a
  procedure that cannot reach its target is reported with its measurements.
- `docs/circuit/calibration.md` records it all, including the scale checks.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass in debug.
- `docs/work/calibration-2-report.md`: at most 40 lines of plain prose, with what was done, the
  evidence, what failed and the commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
