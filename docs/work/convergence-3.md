# Worker brief: a stray capacitance on every node, and the convergence study again

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/decisions.md` (D28 to D44, in particular D40 and D42), `docs/circuit/convergence.md` (both
studies) and `docs/work/convergence-2.md` (the second study's brief, whose cases, rungs, targets
and choice this study repeats) first.

## The task and why

The whole voice cannot yet be solved to a converged answer (D42): every setting tighter than
reltol 1e-3 collapses somewhere, the loose ones leave the VCOs jittering, 6 to 26 % of steps are
rejected, and every section alone runs at reltol 1e-6. The owner chose the first remedy: **a stray
capacitance of 1 pF from every node to ground**, ngspice's `.option cshunt=1e-12` (the manual:
"adds a capacitor from each voltage node in the circuit to ground"). Every real board node has a
few picofarads to ground; the model has nodes with none (behavioural sources' outputs, macro
internals, switch and transistor terminals), which makes the equations stiff at every switching
edge. At 1 pF the time constants are nanoseconds: inaudible, but enough to give every node a
physical one. Recorded on merge as decision D45 and assumption A29.

1. **Add it** as a stated lab constant (`STRAY_CAPACITANCE`, 1e-12 F) written as `.option cshunt`
   into every note's netlist (`voice.rs`'s options) and every short voice, patch and section test
   that the reference depends on; not into the device tests (they test cards against sheets).
   Measure what it moves at the default patch and say so: each VCO's pitch, each filter's
   self-oscillation, the envelope times (calibration will absorb the pitch and filter shifts).
2. **The study again**, exactly as the second study's brief defines it (its four cases, its
   rungs from L0 to L3e and L5, D40's targets, the choice against L3e proved at half its step,
   the preview), with this one change. A collapse is a result (D33). Cost and rejected fraction
   for every run; all of a case's rungs on one machine (Linux workstation when its load is below 24,
   otherwise the Windows machine through the kit's native slots).
3. **If a setting qualifies:** its proof at half the step, the preview setting with its speed-up,
   `REFERENCE_OPTIONS` and `PREVIEW_OPTIONS` set in the lab, `convergence.md` with this study as
   its current section (the two earlier studies as history), the report.
   **If none qualifies:** each rung's gaps, whether the collapses and the rejected fractions fell
   compared with the second study, and stop.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts, the device cards, the trims, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download.

## Done when

- The stray capacitance is a stated constant in every note's netlist, with what it moves measured.
- All the study's runs are recorded; a setting is chosen and proved, with a preview setting, or the
  gaps reported with the comparison to the second study.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, fmt and clippy pass.
- `docs/work/convergence-3-report.md`: at most 40 lines of plain prose.

Commit as you go on your branch, `w/convergence-3`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
