# Worker brief: patch cables, the owner's manual's patches, and the reference set's plan

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md` (its
deliverable 14 and the scope), `docs/decisions.md` (D17, D18, D23, D28, D29, D31, D35, D37, D41)
and `docs/circuit/conventions.md` first.

## The task and why

The reference set (the brief's deliverable 14) covers the default patch, each control at its
minimum, middle and maximum one at a time, every switch position, notes across the keyboard,
the owner's manual's patches (at least ten), and the patch-panel modules through documented
patches. The voice so far plays only with no cables (D29). Three pieces are needed before the
reference can be planned and run; another worker is choosing the solver settings meanwhile.

1. **Patch cables in the lab:** a patch is a panel (as `Panel`) and a list of cables from one
   jack to another. Inserting a cable opens that jack's switched normal where the drawing draws
   one (D18) and joins the two jacks' nets; `voice::sections` (D29) then includes every section
   the cables connect. Jacks by their printed designators and panel names; a table of every jack
   (designator, panel name, input or output, its net, its normal if drawn) in
   `docs/circuit/panel.md`, from the drawings and the block diagram (service PDF page 12), each
   checked in a crop. Tests: a cable opens exactly the normal drawn, joins the right nets, and
   brings in exactly the connected sections.
2. **The owner's manual's patches:** read `~/.cache/ms20-sources/KORG_MS-20_UserManual.pdf` for
   every patch it documents with a panel drawing or settings (the basic sound, its examples, the
   patch-panel examples). Transcribe at least ten as data (`crates/ms20-lab/src/patches.rs`):
   each knob's position and each cable, with the manual's page. A knob drawn at a number is an
   electrical fraction for a "B" pot (A5); for an "A" pot no law is drawn: use a stated generic
   law as an assumption (number it for the lead), list every patch that depends on it, and keep
   the position also as the drawn number so the law can change later. Each patch must join and
   converge for 25 ms with D28's start (CPU-limited, the bounded method). The sample-and-hold, the
   noise and the modulation VCA come in through these patches: where one fails to converge in the
   voice, report it with the bounded evidence (time, element, smallest steps) and stop on that
   patch, not the task.
3. **The reference set's plan:** `docs/circuit/reference-plan.md`: the list of notes (each a
   name, its patch or the control varied, the key, the note's length rule: the key held 0.5 s and
   the release run until -60 dB or 1 s, at most 4 s), grouped as the brief's coverage asks, with
   the count, and each note's estimated CPU cost from the voice's measured cost (about 320 CPU s
   per simulated second at the provisional settings, `timing.md`; the study may change it: give
   the estimate as a formula of that rate). Keep the total near 80 notes; say what is left out
   and why.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts, the device cards, the trims, the solver options, `crates/ms20-lab/src/
convergence.rs` (another worker's), `main`, any other branch, any remote, `~/Code/ms20-reference`,
other repositories, the machine's settings, other users' processes. No push, no merge, no
download.

## Machines

Linux workstation through the kit's slots when its load is below 24; otherwise the Windows machine through
the kit's native Windows slots, recording the machine.

## Done when

- Cables work as drawn, with their tests; `panel.md` lists every jack.
- At least ten of the owner's manual's patches are data, each joining and converging for 25 ms,
  or reported with bounded evidence.
- `reference-plan.md` lists the notes, their count and their cost formula.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, fmt and clippy pass.
- `docs/work/patches-report.md`: at most 40 lines of plain prose.

Commit as you go on your branch, `w/patches`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
