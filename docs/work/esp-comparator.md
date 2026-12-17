# Worker brief: the comparator card's state node, and the processor's frequency-to-voltage range

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/circuit/esp.md`, `docs/circuit/components.md` and `docs/work/transcribe-aux-report.md`
first; they hold the project's rules, and this brief adds to them.

## The task and why

The external signal processor (KLM-129) is checked as a block of its own (D4, D24). Its operating
point is reached only by source stepping, with "singular matrix: check node x_esp_ic2_b.s" on the
way, and wider frequency-to-voltage fixtures warn the same way at `x_esp_ic2_a.s` and
`x_esp_ic2_c.s`, so the converter's tracking across its range is not yet validated. The node is
the uPC339 comparator card's internal state (`crates/ms20-lab/src/models.rs`, `comparator`): its
only DC conductance is the behavioural source's own derivative. The previous worker proposed
writing it in Norton form: a physical resistor of the same value from `s` to `vn`, and a
behavioural current source of `target / r` into `s`, which gives the same equation at full
strength. Only the processor uses this card.

1. **Make the change** in the card, and show nothing measured by the device tests moved: run
   `cargo test -p ms20-lab --test devices`, and repeat the earlier mutation (the card's `tau` to
   1e-6 fails `upc339_proxy_response_saturation_sink_and_bias`), then restore it.
2. **Run the processor again**: does its operating point still need source stepping, and does
   the warning remain? Update the exact-warning gate in its convergence test to what is now true:
   if the warning is gone, accept no warning at all.
3. **The frequency-to-voltage converter across its range:** tones across the range the manual
   gives (specification pages, PDF 2 and 3) with the processor's controls set so the tone reaches
   the converter, the output voltage tabulated against frequency beside the manual's figures, in
   `esp.md`, with a named test for the points.
4. **`components.md`:** the card's change and why.

If the warning does not go away, characterise it (which source-stepping level, which node) and
stop there with the evidence; don't try another form of the card.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), every
section's parts, the other device cards, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download.

## Done when

- The card is in Norton form and the device tests pass, the mutation still failing.
- The processor's convergence test passes with its gate set to what is now true.
- The converter's output across its range is tabulated beside the manual with a named test, or
  the remaining warning is characterised.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass in debug.
- `docs/work/esp-comparator-report.md`: at most 30 lines of plain prose.

Commit as you go on your branch, `w/esp-comparator`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
