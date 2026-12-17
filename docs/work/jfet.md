# Worker brief: the 2SK30A card under the voice's switching JFETs

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/circuit/components.md`, `docs/circuit/convergence.md` and
`docs/work/convergence-report.md` (on branch `w/convergence`) first.

## The task and why

Every element named by a time-step collapse in the typed voice so far has been a 2SK30A JFET:
the sample-and-hold's F1, VCO1's Q5, VCO2's Q8, and the keyboard's hold switch J23, which now
collapses the convergence study's driven low-pass case at its rung L2 (reltol 1e-4, trtol 7,
2 us maximum step) at 231.022 ms, "Timestep too small ... trouble with j2sk30agr-instance
j_keyboard_j23", while looser rungs complete. A failure that moves from part to part points at a
shared model. The 2SK30A cards (`J2SK30AO`, `J2SK30AGR` in `crates/ms20-circuit/src/devices.rs`,
written by `crates/ms20-lab/src/models.rs`, `jfet`) have no ohmic source or drain resistance, a
gate junction of IS 1e-14 with no emission coefficient given, and PB 2 V fitted to two
capacitance anchors (`components.md`).

1. **Characterise the collapse** on the convergence branch's failing deck (`w/convergence`,
   `docs/work/convergence-study/`; merge `w/convergence` into your branch to have its code):
   what happens at 231 ms (which key event, if any), J23's terminal voltages and currents
   through the last accepted steps (is its gate junction forward biased, how much gate current,
   how fast does the gate move), and the same for the earlier collapses if their decks are at
   hand (`docs/work/convergence-d28/`, `docs/work/convergence-d29/`).
2. **The card against its sheet:** what the cached Toshiba sheet (`~/.cache/ms20-sources/
   2SK30A.pdf`) gives that the card lacks: an on-resistance or a drain-current curve from which
   the source and drain ohmic resistances follow, the gate's forward characteristic or leakage.
   Write the missing figures as data-sheet derived (DS or DC) where the sheet gives them, generic
   (GS) only where it doesn't, in `devices.rs` with a device test for each new figure (the
   figure written in the test, never the card's own field), and `components.md`.
3. **One test of the change:** run the failing L2 deck with the revised card, and the earlier
   failing gate decks if at hand; report pass or fail, with the same measures. If the collapse
   remains, stop and report what step 1 showed; no other remedy.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts, the other device cards, the trims, the solver options, `main`, any other branch,
any remote, `~/Code/ms20-reference`, other repositories, the machine's settings, other users'
processes. No push, no merge into `main`, no download.

## Done when

- The collapse is characterised (step 1) in `docs/work/jfet/README.md`.
- The 2SK30A cards carry every figure their sheet gives, each tested; `components.md` updated.
- The failing L2 deck has been run with the revised card, the result reported.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `docs/work/jfet-report.md`: at most 30 lines of plain prose.

Commit as you go on your branch, `w/jfet`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
