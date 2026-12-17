# Worker brief: the output group, and the default note as a chain

Written 2026-11-04 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`, the
last records of `docs/decisions.md` (D40, D45 to D56), `docs/work/block-chain.md`,
`docs/work/block-chain-continuation.md`, `docs/work/filters-l3-report.md`,
`docs/work/ngspice-mechanism-report.md` and `docs/circuit/block-chain.md` first.

## The task and why

The control, oscillator and filter groups now have proved settings (D46, D47, D56), and the
pitch trims are calibrated on them (D55). What remains of the block chain (D45) is the output
group, the note as a whole chain, and the check of the chain against the whole voice. The note's
WAV is the first thing the owner will hear.

1. **The filters' half step below the knot spacing (D56):** L1's own half-step proof compared
   2 us with 1 us, but the 1 MHz audio knots already bound the step to 1 us, so the two runs were
   identical. Run the filter fixture at L1 with a 0.5 us maximum step against L1 at 2 us, same
   inputs, D40's measures (D47's -55 dB residual on outputs containing the VCOs).
2. **The output group** (the VCA, Q19 and its emitter amplifier, the main output with the
   headphone inputs' load, D17), as `block-chain-continuation.md` prescribes: the ladder, the
   chosen setting against the finest rung, its half step below the knot spacing, and its grids
   proved at that setting. **Every replay obeys D54:** no control knot shares a time with an
   audio knot (the control grid offset by 0.25 us, as filters-l3 did), checked on the written
   deck by a test.
3. **The default note as a chain**, with `Trims::FACTORY` as it now is (D55): the control group,
   the oscillators, the filters and the output in order, each at its chosen setting, for the
   whole note (the D28 held start, the key held 0.5 s, the release to its end or 1 s, as the
   continuation says), each run cached by its deck's and its inputs' hashes. The control and
   oscillator traces must be made again on the new trims. If a group does not complete the
   note's length, record the time and device and stop there.
4. **The check that matters (D45):** the same default note as the whole voice at L1 (reltol 1e-3,
   2 us), where the whole voice completes, against the chain at L1 everywhere, with D40's
   measures (each VCO's period, the envelope times at their nodes, the output's harmonics and
   aligned residual with VCO2 at 0, D47's -55 dB). The difference is what the cuts cost; it must
   be well inside the targets. If a cut costs more, say which and why.
5. **The note's WAV:** from the chain at the chosen settings, 96 kHz 32-bit float, 1.0 = 1 V at
   the main output, with a JSON of its settings, the ngspice version, the options, the trims and
   the machine; and a listening copy with its DC removed, 5 ms fades and its tail not cut short.
   Write `docs/circuit/preview.md` with a one-row table saying what the note is and how it was
   made. The WAVs stay out of git if larger than 5 MB in total; say where they are.

## Branch and machine

Your own checkout, on a new branch: `git switch -c w/chain-note main`. Your own
`CARGO_TARGET_DIR` (`~/.cache/ms20-target-chain-note`). Linux workstation, through the kit's slots (every
comparison on one machine, D50). Check `nice` first; builds and simulations at nice 19 under
`ionice -c3`, with `CARGO_BUILD_JOBS=4`; `MS20_CHAIN_SHARE_SLOTS=1` where the chain's checks need
it. If another project's lead asks the lead for the timing lock, the lead will tell you to pause.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), any part
value, trim, device card or solver rung, ngspice, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download. Put proposals in your report.

## Done when

- Items 1 to 5 done, or stopped at a recorded collapse or a cut that costs too much, with logs,
  hashes and CPU times.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` pass in debug, skipping by name the
  three patch tests (`every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`,
  `retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`,
  `cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`), whose deck hashes
  the lead regenerates.
- `docs/work/chain-note-report.md`: at most 40 lines of plain prose, with the evidence and the
  commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
