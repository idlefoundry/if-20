# Worker brief: the filters at L3 with a documented accuracy

Written 2026-11-04 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`, the
last records of `docs/decisions.md` (D40, D45 to D53), and on `w/dyadic-grid` (which carries
the block chain, the Korg35's cards and the two experiments) `docs/work/block-chain-continuation.md`,
`docs/work/block-chain-report.md` and `docs/work/korg35-devices-report.md` first.

## The task and why

The filter group collapses at the tight rungs for a numerical reason in ngspice that follows the
clock (D51, D52); a research worker is reading ngspice's source for the mechanism beside you. The
owner chose to go on meanwhile with the filters at L3 (reltol 1e-4, trtol 1, 2 us maximum step),
which completed 0.3 s, with a documented accuracy in place of a full proof (D53). On the decimal
grids (100 kHz control, 1 MHz audio), as the uniform study ran them, with the Korg35's cards of
D49:

1. **The audio grid at L3:** 1 MHz against 2 MHz for 0.3 s, D40's measures on the filter
   outputs (D47's -55 dB residual for outputs containing the VCOs).
2. **The half step over the window it completes:** L3 against L3h (1 us) over the first 240 ms,
   where L3h completes; the same measures. Say plainly that this is a proof over a window, not
   over the note.
3. **The note's length:** the oscillator group and then the filter group at L3 over the whole
   default note (its control prefix is complete for 1.570014 s), to see whether L3 completes it.
   If either collapses, record the time and device and stop there; that is a finding.
4. **If 1 to 3 pass,** record the filters' setting and its documented accuracy in
   `docs/circuit/convergence.md` (or the block chain's document), and stop: the output stage
   and the VCA cuts are the next task.

The trims will change under the calibration task beside you; the filters' convergence does not
depend on them, so use the traces and trims as on `w/dyadic-grid`.

## Branch and machine

Your own checkout, on a new branch: `git switch -c w/filters-l3 w/dyadic-grid`. Your own
`CARGO_TARGET_DIR` (`~/.cache/ms20-target-filters-l3`). Linux workstation, through the kit's slots, since
the comparisons are with runs made there (D50). Check `nice` first; builds and simulations at
nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4`. Another worker (calibration) simulates at
the same time: share the slots.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), any part
value, trim, device card or solver rung, ngspice, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download. Put proposals in your report.

## Done when

- Items 1 to 3 run (or stopped at a recorded collapse), each with its log, hashes and CPU time;
  item 4 if they pass.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and the
  workspace tests pass in debug with `REQUIRE_NGSPICE=1`, skipping the three patch tests by name
  as `w/filter-time` did.
- `docs/work/filters-l3-report.md`: at most 40 lines of plain prose, with the evidence and the
  commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
