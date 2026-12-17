# Worker brief: replay grids on exact binary fractions of a second

Written 2026-11-04 by the lead for one worker. Read the shared-machine rules, the last records of
`docs/decisions.md` (D45 to D51), `docs/work/filter-time-report.md` and its evidence (on
`w/filter-time`), and `docs/work/block-chain-continuation.md` first.

## The task and why

The filter group's collapses follow the simulated clock, not the circuit (D51): with every
replay delayed 20 ms, L3q still failed at 125.03 ms. Every collapse starts just after the time
crosses a power of two set by the maximum step (62.5 ms at 0.25 us, 125 ms at 0.5 us, 250 ms at
1 us), where the floating-point spacing of the time doubles against ngspice's minimum step
(1e-11 of the maximum step). Each replayed PWL knot is an ngspice breakpoint, a million a second
on the 1 MHz audio grid, and decimal knot times such as 6.26170000000000060e-2 are not exact in
binary. The lead's candidate cure: put every knot on an exact binary fraction of a second, so
that every knot time and every difference between knots is exactly representable.

**The experiment, one run:** the L3q case exactly as `w/filter-time` ran it before the delay
(no 20 ms hold), except that the replays are rebuilt on dyadic grids by the same centred
interval-mean method (D46): audio at 2^-20 s (about 1.048576 MHz), control at 2^-17 s (about
131.072 kHz), each knot time written so that it parses back to exactly k * 2^-n (check this in a
unit test on the written text). The `.tran` stop and every other time in the deck should also be
exact binary fractions where they are yours to choose; say which are not. Nothing else changes:
cards, trims, solver options, fixture, machine.

- **Completes 0.3 s:** the cure holds for this case. Then run the L3e case (0.25 us) the same way
  once, since it failed earliest; report both.
- **Collapses:** record the time and the device, and stop. The rounding of knot times is then
  not the mechanism.

Do not prove the new grids against their halves here; that follows if the cure holds.

## Branch and machine

Work in your own checkout on a new branch: `git switch -c w/dyadic-grid w/filter-time`. Use your
own `CARGO_TARGET_DIR` (`~/.cache/ms20-target-dyadic-grid`). Run on **Linux workstation**, through the
kit's slots, where the collapses were made (D50). Check `nice` first; run builds and simulations
so they sit at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4`. Another worker
(calibration) simulates at the same time: share the slots.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), any part
value, trim, device card or solver option, ngspice itself, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download. Put proposals in your report.

## Done when

- The dyadic L3q run has completed or collapsed, and if it completed, the dyadic L3e run too.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and the
  workspace tests pass in debug with `REQUIRE_NGSPICE=1`, skipping the three patch tests by name
  as `w/filter-time` did.
- `docs/work/dyadic-grid-report.md`: at most 30 lines of plain prose, with the evidence and the
  commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

This task is the experiment; when it is done, stop. Two hours on one failure or anything outside
this task: stop, commit and write the report. Never answer a failure by tightening tolerances or
by adding experiments.
