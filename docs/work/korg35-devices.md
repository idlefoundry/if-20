# Worker brief: the Korg35's transistors from their sheets, then the filters again

Written 2026-11-04 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`, the
last records of `docs/decisions.md` (D32, D38, D45 to D48), `docs/circuit/components.md`,
`docs/work/block-chain-continuation.md` and `docs/work/block-chain-report.md` (both on
`w/block-chain`) first.

## The task and why

The block chain (D45) stopped because the filter group collapses at the tight solver settings:
the L3e baseline's 2 MHz audio-grid member at 62.85 ms, L3h at 250.01 ms and L3q at 125.03 ms,
each naming the high-pass or low-pass filter's Q4. The Korg35's own transistors are still
generic cards, because their data sheets were missing; the owner has now downloaded them (D48).

1. **Q2SC1623 (each Korg35's Q1 to Q3) and Q2SA812 (Q5) from their sheets**,
   `~/.cache/ms20-sources/2SC1623.pdf` and `2SA812.pdf` (NEC), read in zoomed crops. Derive
   every parameter a sheet constrains (hFE at its stated condition, Cob, fT, VBE, VCE(sat),
   breakdowns where the card models them); Korg's gain rank is unknown, so say which rank you
   take and why, as a proposed assumption. Mark the rest GS, as `components.md` does. Replace
   `q2sc1623_generic_assumptions` and `q2sa812_generic_assumptions` with tests that fail when a
   card leaves its sheet's figures, in the shape of the other data-sheet tests.
2. **Every other card stays exactly as it is.** Q2SC1685S, Q2SA564S and Q2SC644R inherit from
   Q2SC1623 and Q2SA812 today: move today's generic values into a named base they inherit from
   instead, so their netlist cards are byte-identical. A test shows that every section's netlist
   other than the two Korg35 chips (high-pass IC9, low-pass IC10) is unchanged.
3. **The 2SK94 (Q4) gets D32's ohmic resistances.** Its card has none; D32 gave the 2SK30A
   1 ohm at each terminal because zero is not a physical value. The lead's instruction is to
   apply the same rule to the 2SK94: take a figure from `2SK94-NEC.pdf` if it gives one,
   otherwise 1 ohm per terminal marked GS, with its existing qualified anchors still passing.
4. **One experiment: the four failed filter cases again**, with the same recorded traces,
   grids, fixtures and solver rungs as the uniform study, only the cards changed (the L3e pair
   at 1 and 2 MHz audio, L3h, L3q). Run them through the lab's existing study commands.
   - If all four complete: continue the filter group's ladder as
     `block-chain-continuation.md` prescribes, up to a chosen filter setting proved at half its
     step and its audio grid proved again at that setting. Then stop: the output stage and the
     VCA cuts are the next task.
   - If any of them collapses: record the time and the device named, and stop. Do not diagnose
     further.

The trims will change under the calibration task running beside you; the filters' convergence
does not depend on them, so use the traces as recorded.

## Branch and machine

Work in your own checkout on a new branch from the unmerged block chain:
`git switch -c w/korg35-devices w/block-chain`. Use your own `CARGO_TARGET_DIR`
(`~/.cache/ms20-target-korg35-devices`). Linux workstation only, through the kit's slots; it is heavily
loaded by other jobs, which the slots and the lock handle. Check `nice` first; run builds and
simulations so they sit at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4`. Another
worker (calibration) simulates at the same time: share the slots, don't wait on each other.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), any part
value or trim, any device card other than the three named, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download. Put proposals in your report.

## Done when

- Both cards derive from their sheets with tests that enforce the figures; the 2SK94 has its
  ohmic resistances; every other netlist is shown byte-identical by a named test.
- The four filter cases have run once with the new cards, each result recorded with its log,
  hashes and CPU time; and, if they completed, the filter setting is chosen and proved.
- `components.md` updated; `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all --
  --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass in debug.
- `docs/work/korg35-devices-report.md`: at most 40 lines of plain prose, with what was done, the
  evidence, what failed and the commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
