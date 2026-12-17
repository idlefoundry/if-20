# Worker brief: does the filter collapse follow the circuit or the clock?

Written 2026-11-04 by the lead for one worker. Read the shared-machine rules, the last records of
`docs/decisions.md` (D45 to D50), and on `w/korg35-devices` its
`docs/work/korg35-devices-report.md` and `docs/work/korg35-devices-evidence/` first.

## The task and why

The block chain's filter group collapses at the tight settings with "Timestep too small" naming
the high-pass filter's Q4 (`j_hp_ic9_q4`), at the same times before and after the Korg35's cards
changed (D49). Each collapse starts just after the simulated time crosses a power of two, the
one matching its maximum step:

| Rung | Maximum step | Collapse | Power of two just before it |
|---|---|---|---|
| L3e, 1 MHz audio grid | 0.25 us | 62.62 ms | 62.5 ms (2^-4 s) |
| L3e, 2 MHz audio grid | 0.25 us | 62.85 ms | 62.5 ms |
| L3q | 0.5 us | 125.03 ms | 125 ms (2^-3 s) |
| L3h | 1 us | 250.01 ms | 250 ms (2^-2 s) |
| L3 | 2 us | completes 0.3 s | (500 ms is past the run) |

ngspice's minimum step is 1e-11 of the maximum step, and the floating-point spacing of the
simulated time doubles at each power of two, so the lead's candidate is numerical, not the
circuit. Already ruled out: the control and audio replays put their coincident knots at exactly
the same values (checked on the 1 MHz deck).

**The experiment (the owner's choice, D49), one run:** the L3q case (0.5 us, the cheapest at
about 360 analysis CPU seconds) exactly as `w/korg35-devices` ran it, except that every replayed
source first holds its own t = 0 value for 20 ms, so that every circuit event happens 20 ms
later, and the run is 20 ms longer. Nothing else changes: cards, trims, solver options, grids,
fixture, machine.

- **Follows the circuit:** it collapses at about 145.03 ms. The cause is in the circuit near
  125 ms of its own time; the power-of-two pattern was coincidence.
- **Follows the clock:** it collapses just after 125 ms of simulated time (before 145 ms), or
  otherwise not at 145.03 ms. The cause is numerical.
- **It completes:** report it as it is; that also says the pattern was not the circuit's.

Write down which prediction it met, with the log, the deck's hash and the CPU time.

**Only if it follows the clock**, read the cached ngspice manual
(`~/.cache/ms20-sources/ngspice-manual.pdf`) for documented options or settings that bear on
the minimum time step or on time resolution, and propose a cure in your report. You may run the
same shifted case once more with one documented cure, nothing else changed; that is the last
run. Do not try options one after another.

## Branch and machine

Work in your own checkout on a new branch: `git switch -c w/filter-time w/korg35-devices`. Use
your own `CARGO_TARGET_DIR` (`~/.cache/ms20-target-filter-time`). Run on **Linux workstation**, through
the kit's slots, because the collapses being compared were made there and another machine's
ngspice build differs in its last bits (D50). Check `nice` first; run builds and simulations so
they sit at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4`. Another worker (calibration)
simulates at the same time: share the slots.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), any part
value, trim, device card or solver rung, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download. Put proposals in your report.

## Done when

- The shifted run has completed or collapsed, and the report says which prediction it met.
- At most one cure run, only as described.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and the
  tests of what you touched pass in debug with `REQUIRE_NGSPICE=1`. The workspace's patch tests
  are load-gated and their recorded hashes are stale after D49; skip them by name and say so.
- `docs/work/filter-time-report.md`: at most 30 lines of plain prose, with the evidence and the
  commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

This task is the experiment; when it is done, stop. Two hours on one failure or anything outside
this task: stop, commit and write the report. Never answer a failure by tightening tolerances or
by adding experiments.
