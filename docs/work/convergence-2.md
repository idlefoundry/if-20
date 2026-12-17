# Worker brief: the convergence study, again, on the calibrated voice

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/decisions.md` (D28 to D39), `docs/circuit/convergence.md` (the first study, its thirty runs
and its tables), `docs/work/smoothness/README.md` and `docs/work/bjt-ohmic/README.md` first.

## The task and why

The brief's deliverable 9: solver settings chosen by a convergence study, the choice proved by
running again at half the time step. The first study (D33, D34) showed the voice not yet
converged in the step and collapsing at tighter tolerances. Since then: each VCO reset is
physical (D38: 30 mA, not 0.5 A), and the rungs at reltol 1e-4 with 1 and 0.5 us steps complete;
R169 is 4.3k (D35), so EG2 sustains; the voice is calibrated (`Trims::FACTORY`, D37), so both
filters self-oscillate at 500 Hz and the VCOs are in tune. Run the study again on this voice.
The study's code is in `crates/ms20-lab/src/convergence.rs`; reuse it.

1. **The cases, 0.3 s each with D28's start:**
   - **plain:** the voice's default patch. Measure each VCO's period at its own node, and the
     envelope times (attack, decay, release) at EG2's VCA and VCF outputs and at EG1's
     distribution node, not at the main output, where the two VCOs beat.
   - **plain, single VCO:** the same with VCO2's mixer level at 0 (its oscillator connected and
     running). Measure the output's first ten harmonics and the residual after aligning its period.
   - **bright:** both VCOs at their highest range, sawtooth, both filters open.
   - **self-oscillating:** both VCO levels at 0, cutoff 5 and the low-pass filter's peak at 10 (the
     factory's 7-4 condition, about 500 Hz now): its period, its harmonics, the aligned residual.
2. **The rungs**, Gear order 2 throughout: at reltol 1e-4 and trtol 1, maximum steps of 2, 1, 0.5
   and 0.25 us (the last is the reference the others are measured against); at reltol 1e-3 and
   trtol 7, maximum steps of 4 and 2 us (candidates for the preview); at reltol 1e-5, 0.5 us, for
   information. A collapse is a result (D33). Every run under a CPU limit, with its cost and its
   rejected-step fraction.
3. **The targets** (the lead's decision D40, recorded on merge): ten times finer than what the
   real-time stage will be scored to (the TR-808's D37: pitch 1 cent, decay 1 %, 0.5 dB, a
   residual 40 dB under). Each period within 58 parts per million (0.1 cent); each envelope time
   within 0.1 %; each of the first ten harmonics within 0.1 dB; the aligned residual at most
   -60 dB against the case's RMS.
4. **The choice:** the loosest rung that meets every target and start guard in all four cases
   against the 0.25 us rung, then its proof: the same measures between the chosen rung and the
   chosen rung at half its maximum step. Also the **preview**: the loosest rung whose periods are
   within 1 cent and residual at most -40 dB, with its speed-up over the chosen setting. If no
   rung meets the targets, report each rung's gaps and stop.
5. **`docs/circuit/convergence.md`** rewritten for this study (the first study kept as its
   history section), the lab's constants (`ReferenceOptions` and `PreviewOptions`, used by
   `note`), and the report.

## Machines

Linux workstation through the kit's slots when its load is below 24; otherwise the Windows machine through
the kit's native Windows slots (as the reset experiment did), recording the machine for every run.
A comparison between two runs is valid only when both were made on the same machine: run all of a
case's rungs on one machine.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts, the device cards, the trims, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download.

## Done when

- The four cases on every rung are recorded, with costs and rejected fractions.
- A rung is chosen against the targets and proved at half its step, and a preview setting found;
  or the gaps are reported.
- `convergence.md`, the lab's constants and `docs/work/convergence-2-report.md` (40 lines at most)
  are committed; `REQUIRE_NGSPICE=1 cargo test --workspace`, fmt and clippy pass.

Commit as you go on your branch, `w/convergence-2`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
