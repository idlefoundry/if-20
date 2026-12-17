# Worker brief: the reference as a chain of blocks

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/decisions.md` (D28 to D44, D42 in particular), `docs/circuit/convergence.md` (the first two
studies; a third, with a 1 pF stray capacitance on every node, made the collapses worse: 18 of 28
runs against 11, on branch `w/convergence-3`, not part of this task) and `docs/work/smoothness/README.md` first.

## The task and why

The whole voice cannot be solved to a converged answer (D42): two studies and a stray capacitance
on every node leave collapses at every setting tighter than reltol 1e-3, while every section alone solves
at reltol 1e-6. The owner's second option: make the reference a chain of blocks, each block (or
tightly coupled group) simulated on its own at tight tolerance, driven by the previous block's
simulated output and loaded by the next block's input. The voice's signal flow with no cables is
feed-forward, so the chain is exact apart from the loading at each cut, which this task models
and measures.

1. **The groups and the cuts:**
   - **control:** keyboard, total modulation, modulation generator, EG1 (with its distribution
     and the modulation VCA's load on it, D29) and EG2; its outputs are the VCOs' pitch and
     exponential control, the filters' cutoff modulation, and EG2's VCA control;
   - **oscillators:** VCO1, VCO2, the ring modulator, the selectors and the mixer, together (the
     ring's diodes load the VCOs' internals, `docs/work/smoothness/README.md`); output the mixer;
   - **filters:** high-pass and low-pass together (the high-pass loads the low-pass through
     R108 and R109) with their shared R110/C25 rail; output the low-pass;
   - **output:** the VCA and the main output with the headphone inputs' load (D17).
   At each cut the downstream group sees the upstream output as an ideal source replaying it
   (an inline piecewise-linear source at the upstream run's own accepted time points, never
   resampled coarser), and the upstream group sees the downstream input as its load: the
   downstream input network's passive part as drawn, or a linear equivalent with its derivation.
   List every cut in `docs/circuit/block-chain.md`: the net, the source impedance upstream,
   the load downstream, and why the cut is safe (an op-amp output driving a resistor is the
   usual case).
2. **The note as a chain:** the lab runs the groups in order for a note (the same D28 start, held
   key, release and length rules), each at the chosen group setting, and writes the output WAV
   from the last group. Each group's run cached by its netlist's hash and its input's hash.
3. **The validation that matters:** at the loose setting where the whole voice does complete
   (rung L1 of the studies, reltol 1e-3 and a 2 us step), run the default note both as the whole
   voice and as the chain, and compare them with D40's measures (each VCO's period, the envelope
   times at their nodes, the output's harmonics and aligned residual with VCO2 at 0): the
   difference is what the cuts cost. It must be well inside D40's targets; if a cut costs more,
   say which and why.
4. **Convergence per group:** the second study's ladder (reltol 1e-4 with 2, 1, 0.5 and 0.25 us
   steps, reltol 1e-5 and 1e-6 for information) for each group with its recorded inputs, D40's
   targets on its own outputs, the loosest rung meeting them against its finest, proved at half
   its step, and a preview setting; each group may take its own setting.
5. **Docs:** `block-chain.md` (the groups, the cuts, the validation, the settings), the
   convergence tables in `convergence.md` (this as the current section), the lab's constants,
   the report.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts, the device cards, the trims, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download.

## Machines

Linux workstation when its load is below 24, otherwise the Windows machine through the kit's native slots;
all of one comparison on one machine, recorded.

## Done when

- The default note runs as a chain, its WAV written; the chain-against-whole comparison at L1 is
  tabulated against D40's targets.
- Each group has a setting chosen against its finest rung and proved at half its step, with a
  preview setting; or the gaps are reported.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, fmt and clippy pass.
- `docs/work/block-chain-report.md`: at most 40 lines of plain prose.

Commit as you go on your branch, `w/block-chain`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
