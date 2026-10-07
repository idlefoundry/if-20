# Worker brief: the device models from their data sheets, each tested against them

Written 2026-10-06 by the lead for one Codex worker. Read `AGENTS.md` and `docs/brief.md` first;
they hold the project's rules, and this brief adds to them.

## The task and why

The voice's blocks came over from the archive with their device models
(`crates/ms20-lab/src/blocks/devices.rs`). The archive's own reviewers found several of them
short of their data sheets (`~/Code/ms20-reference/docs/ms20/review-transcription.md`, lines 835
to 845 and 969 to 978): the Korg35's JFET with about 2 mS of transconductance against at least
4 mS and 4 and 2 pF against 13 and 2.6 pF; the 4558 with 80 nA of bias current flowing the wrong
way and 1.7 V/us of slew against 60 nA and 1 V/us; the TL081 and CA3140 off theirs; the CMOS
parts without their protection and with half their input capacitance; single-pole op-amp
macros with behavioural "power-on" functions written for the mains-powered voice. The brief
requires every model from its data sheet and tested against it before anything long is rendered.

1. **Write the models as typed data** in `crates/ms20-circuit/src/devices.rs`, in the shape of
   `~/Code/808-circuit/crates/tr808-circuit/src/devices.rs` (`Bjt`, `Diode`, `Jfet`, `OpAmp`,
   `Comparator`, and a CMOS gate type), with the netlist cards written in a new
   `crates/ms20-lab/src/models.rs`.
   Where the TR-808 or the SY-1 (`~/Code/mc-79/crates/mc79/src/devices.rs`) already has a
   data-sheet model of the same part, reuse it and cite it: the uPC4558 (`OA4558`), the
   2SC945 (`Q2SC945`, the VCA's selected transistor), the 2SK30A (the method of `J2SK30AY`, with
   the MS-20's ranks), the 2SC1583 (`Q2SC1583`), the TL08x (`OATL082`), the LM339-class
   comparator. The rest from the cached sheets in `~/.cache/ms20-sources`
   (`docs/circuit/sources.md` lists them): the 2SC1685 (rank S), the
   2SA564 (rank S), the CA3140, the CD4007UB, CD4011B and CD4069UB at 15 V, the uPC339, the
   2SK94. Which part sits where is in `docs/circuit/carryover.md` ("Device model provenance"),
   the archive's `docs/ms20/components.md` and the archive's blocks
   (`~/Code/ms20-reference/crates/daw-ms20-lab/src/devices.rs`, `logic.rs` and the block files).
2. **Drop the behavioural power-on functions** (`MS_OP_ACTIVE`, `MS_COMP_ACTIVE` and the like):
   the voice runs from ideal rails and the parts are always powered.
3. **A test per model** (`crates/ms20-lab/tests/devices.rs`) that measures in ngspice each
   figure the model claims from its sheet, at the sheet's own test conditions, with the sheet's
   limits as the tolerance: a transistor's hFE at its rank's test point, VBE at 1 mA, Cob; a
   JFET's IDSS and pinch-off within the rank, its forward transfer admittance, Ciss and Crss;
   an op-amp's gain, gain-bandwidth, slew rate, output swing and bias current; a comparator's
   response time and output saturation; a CMOS gate's thresholds and output current at 15 V.
   Every test fails on NaN or a missing ngspice (`REQUIRE_NGSPICE=1`).
4. **`docs/circuit/components.md`:** every model with its parameters, the provenance of each
   (DS data sheet, DC derived from a data-sheet curve, GS generic or assumed, FIT fitted) and a
   confidence, as the TR-808's file does. Say plainly where no data sheet exists.
5. **The Korg35's devices** (2SC1623 as Q1 to Q3, 2SK94 as Q4, 2SA812 as Q5, from Korg's letter):
   the 2SK94's sheet is cached; the 2SC1623 and 2SA812 sheets are not. Don't download them: list
   each wanted file with its URL, size and why in your report, and model them meanwhile as
   generic parts of their kind, marked GS and low confidence. The Korg35's reverse-mode
   behaviour (its "BR4") is a separate question; keep the archive's value and mark it assumed.
6. **Leave `crates/ms20-lab/src/blocks/` alone.** Another worker is porting the voice's blocks
   there right now; switching the blocks to your models is the next task, after both branches
   are merged. Your tests build their own small test circuits from your cards.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md` (the lead's), `crates/ms20-lab/src/blocks/`, `main`, any other branch, any remote, `~/Code/ms20-reference` (read only), other
repositories, the machine's settings, other agents' processes. No push, no merge, no download.

## Done when

- Every device the voice's blocks use has a model in `crates/ms20-circuit/src/devices.rs` with
  its card in `crates/ms20-lab/src/models.rs`, and `docs/circuit/components.md` lists it with
  its provenance and confidence.
- `REQUIRE_NGSPICE=1 cargo test -p ms20-lab --test devices` passes, one named test per model's
  figures, each failing if its figure leaves the sheet's limits.
- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `docs/work/devices-report.md`: at most 40 lines of plain prose: what was done, the evidence,
  the models that miss their sheets and why, the data sheets wanted, and the commits.

Commit as you go on your branch, `w/devices`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
