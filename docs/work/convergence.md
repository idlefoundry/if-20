# Worker brief: the convergence study

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/circuit/timing.md`, `docs/work/voice-report.md` and the TR-808's study
(`<tr808-lab>/docs/circuit/reference.md`, "Convergence", and its decision D21) first.

## The task and why

The brief's deliverable 9: the solver settings for the reference are chosen by a convergence
study, never by tightening tolerances to get past a failure, and the choice is proved by running
again at half the time step. The voice runs a note now (`ms20-lab note`), at ngspice's default
tolerances with Gear order 2 and a 2 us maximum step, provisionally.

0. **First, the whole voice:** KLM-128's noise, sample-and-hold, modulation VCA and wheel are
   now typed and merged (D24); add them to the voice's sections in `crates/ms20-lab/src/voice.rs`
   as wired and unpatched (the modulation VCA's control input loads one of EG1's distribution
   branches through J15, which has no normal contact, D18). The voice's 5 ms test must still
   pass; run `ms20-lab note` once and say what changed (pitch, envelope times, cost).
1. **The cases:** the voice's note from `ms20-lab note` (the documented "normal setting" of the
   adjustment procedure, Fig. 1 of the service manual, PDF page 13, if the voice uses it; else
   the voice's default patch), plus two that stress the solver differently: the low-pass filter
   self-oscillating (peak at 10, cutoff at 5, both VCO levels at 0, as Fig. 2 of PDF page 14) and
   the brightest note (both VCOs at their highest range, sawtooth, filters open). 0.3 s each,
   including the key press.
2. **The ladder:** `reltol` 1e-3, 1e-4, 1e-5 and 1e-6; `trtol` 7 (ngspice's default) and 1; the
   maximum step 4, 2, 1 and 0.5 us; Gear order 2 throughout, and the trapezoidal method at the
   chosen point as a cross-check. Not every combination: walk from the loosest towards the
   tightest and say which you ran. Every run under a CPU limit (`ulimit -t`), recorded with its
   CPU time and accepted steps.
3. **The measures, against the tightest setting that completes:** each VCO's period over the
   note's steady part (target: within 10 parts per million), the self-oscillating filter's
   period (10 ppm), the envelopes' attack, decay and release times at the output (0.1 %), the
   first ten harmonics' levels (0.1 dB), and the residual after aligning the two runs' periods
   (target: at most -70 dB against the note's RMS). Write the measuring code once, in the lab,
   with tests that fail on NaN and short input.
4. **The choice:** the loosest setting that meets every target in all three cases, then **proved
   at half its maximum step**: the same measures between the chosen setting and the chosen
   setting with half the step must meet the same targets. Also a fast "preview" setting: the
   loosest that keeps the residual at about -40 dB or better, with its speed-up, for the
   owner's preview (the TR-808's D33).
5. **`docs/circuit/convergence.md`:** the ladder, every run's cost, the measures in tables, the
   choice and its proof, the preview setting; the settings as constants in the lab
   (`ReferenceOptions`, `PreviewOptions` or similar) used by `note`.

## Machines

Linux workstation first (check `uptime`; at most four ngspice runs at once through the kit's slots). If its
load is above 24, you may run on the Windows machine (`ssh windows`; ngspice 47 at
`C:\Spice64\bin\ngspice_con.exe`; PowerShell, no bash; run the netlists the lab writes, at below
normal priority, one directory per run under `C:\Users\lab\ms20-runs\`) and copy the
results back; record the machine for every run, since builds differ in their last bits: a
comparison between two runs is valid only on one machine.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts and device cards, `main`, any other branch, any remote, `~/Code/ms20-reference`,
other repositories, the machine's settings, other users' processes. No push, no merge, no
download.

## Done when

- `docs/circuit/convergence.md` holds the ladder, the costs, the measures, the choice, its proof
  at half the step, and the preview setting; the lab's constants carry them.
- The measuring code has tests; `REQUIRE_NGSPICE=1 cargo test --workspace`,
  `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `docs/work/convergence-report.md`: at most 40 lines of plain prose.

Commit as you go on your branch, `w/convergence`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
