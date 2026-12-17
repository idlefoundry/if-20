# Worker brief: the factory adjustments run on the circuit

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/circuit/conventions.md`, `docs/work/voice-report.md` and the TR-808's
`<tr808-lab>/docs/circuit/calibration.md` (its decision D14) first.

## The task and why

The brief's deliverable 10: the service manual's adjustment procedure (section 7, service PDF
pages 13 and 14) run on the circuit, and the trimmer positions kept as constants that a test
derives again. The trims are midpoints until now (assumption A5). A unit leaves the factory
adjusted so, and the reference uses the adjusted circuit.

1. **The procedures**, each on the voice (`ms20-lab note` and its parts), with the panel as the
   procedure's figure sets it (Fig. 1 on PDF page 13, Fig. 2 on page 14; list every knob's
   position as an electrical fraction, assumption A5, saying where a figure leaves a knob
   unmarked):
   - **7-2, pitch:** VCO1's high and low semi-fixed screws (1 and 2 in Fig. 1) so that C-4 and C-1
     are in tune, repeated until both are, then C-1 to C-4 within +/-2 cents at 8', and every C
     within +/-10 cents at 32', 16', 8' and 4'; then VCO2 (screws 3 and 4) the same way. "In
     tune" is equal temperament at A = 440 Hz (the manual's tuner, a WT-10A, reads that); say
     so as an assumption.
   - **7-3, keyboard pitch voltage:** the KBD CV high and low screws (5 and 6) so that C-3's KBD CV
     OUT voltage is exactly half of C-4's, C-2's half of C-3's, C-1's half of C-2's (the drawing's
     Hz-per-volt keyboard), repeated until all hold. The manual's text has C-2 and C-4 in step
     b where the procedure needs successive halving (`carryover.md`, question 7): follow the
     successive halving and say so.
   - **7-4, filters:** with both VCO levels at 0, the high-pass filter's peak at 10 and the
     low-pass filter's at 0, cutoff knobs at 5, screw 1 sets the high-pass filter's
     self-oscillation to 500 Hz; then the reverse for the low-pass filter with screw 2. The
     manual measures at the PHONES jack; measure at the main output (the same oscillation) and
     say so.
   - **7-1, supply ripple:** already covered by the supply block (`power.md`); cite it.
   Which trimmer is which screw: from the drawing and the figure's numbered screws; record the
   designators.
   Do 7-3 before 7-2 if the keyboard's voltage feeds the VCOs' tuning (it does: the order in
   the manual adjusts the VCOs first, at C-1 and C-4; follow the manual's order and repeat the
   whole sequence until nothing moves, saying how many passes it took).
2. **The method:** solve each adjustment numerically (bisection or a secant on the trimmer's
   electrical fraction, each step a short run of the note, cached by netlist hash), with the
   solver settings in the lab (the convergence study, running beside you, may change them; use
   the lab's current constants and re-run at the end if they changed). Measure pitch from the
   output by the period over at least 20 cycles of the steady part.
3. **The constants:** the trimmer positions as constants in `crates/ms20-circuit` (`Trims`), used
   by every later run, and a test that derives them again from the procedures and checks they
   match within the procedure's own tolerance (2 cents for pitch; 0.1 % for the halving; 1 Hz
   for the filters). That test is slow; mark it `#[ignore]` with a note and run it once here.
4. **`docs/circuit/calibration.md`:** each procedure as run, the panel, the measured values
   before and after, the trimmer positions, the passes, and everything the procedure's
   tolerances let through (for example how far C-1 to C-4 stay from equal temperament).

## Machines

Linux workstation, through the kit's slots; check `uptime`. Another worker runs the convergence study at
the same time: share the machine's four slots, don't wait on each other.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts other than the `Trims` constants, the device cards, `main`, any other branch, any
remote, `~/Code/ms20-reference`, other repositories, the machine's settings, other users'
processes. No push, no merge, no download.

## Done when

- Each procedure has been run on the circuit, its targets met within its tolerances, the trims
  constants committed, and the re-deriving test passed once (its output in the report).
- `docs/circuit/calibration.md` records it all.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `docs/work/calibration-report.md`: at most 40 lines of plain prose.

Commit as you go on your branch, `w/calibration`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments. A procedure that cannot reach its target within the
trimmer's range is a finding: report it with the measurements.
