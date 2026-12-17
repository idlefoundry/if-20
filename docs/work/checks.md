# Worker brief: the circuit against the instrument's own figures

Written 2026-10-07 by the lead for one worker. Read the shared-machine rules, `docs/brief.md`,
`docs/circuit/calibration.md`, `docs/circuit/convergence.md` and the TR-808's
`<tr808-lab>/docs/circuit/checks.md` first.

## The task and why

The brief's deliverable 11: every figure the service manual gives, measured on the calibrated
circuit and tabulated beside it, each miss explained as a transcription error, a model limit or a
documented spread. These checks catch transcription errors nothing else does (the CA-72's pink
noise was caught only by its manual's own check).

1. **The figures** of the specification pages (service PDF pages 2 and 3, `1. SPECIFICATIONS`),
   read in crops, the ones that the circuit in scope can show, among them:
   - VCO1 and VCO2: each scale's octave (32', 16', 8', 4' and VCO2's 2'), VCO1's pulse width
     from 1:1 towards 1:infinity, VCO2's pitch control +/-1 octave, the master tune +/-100 cents,
     portamento's maximum time;
   - both filters: cutoff 50 Hz to 15,000 Hz at the knob's ends, peak from flat to
     self-oscillation, the modulation inputs' ranges;
   - EG1: delay, attack and release up to 10 s; EG2: hold up to 20 s, attack, decay and release
     up to 10 s, sustain 0 to 5 V (R169 is open, D13: measure with 43K and with 4.3k and show
     both);
   - the modulation generator: 0.1 Hz to 20 Hz, its waveform's range, the triangle's 5 V
     peak to peak;
   - the patch panel's levels the voice produces: the keyboard's control voltage 0 to +8 V
     (exponential), its trigger, EG1's outputs (-5 V and +5 V), EG2's reverse output, the
     modulation generator's outputs;
   - and the adjustment procedure's own figures (PDF 13 and 14) as calibrated
     (`calibration.md`: cite, don't repeat).
   The external signal processor's figures are in `esp.md` already: cite them.
2. **Each measured on the circuit** with the reference's solver settings (`convergence.md`), the
   panel set as the figure implies (say how), the controls at their ends as electrical fractions
   (A5), with the measuring code in the lab and a named test per figure (fast ones run in the
   suite; long ones `#[ignore]` with a note, run once here).
3. **`docs/circuit/checks.md`**: a table of figure, condition, the manual's value, the circuit's
   value, and the verdict; every miss explained (a transcription error: say which part and the
   evidence; a model limit: which model; a documented spread: whose). Number the misses for the
   lead to take into `decisions.md`.

## Machines

Linux workstation through the kit's slots (check `uptime`); long runs (the 10 s and 20 s envelopes) may go
to the Windows machine (`ssh windows`; the lab builds there with cargo 1.97.1; clone the
repository's branch into `C:\Users\lab\Code\ms20-circuit-checks`; ngspice 47 at
`C:\Spice64`), recording the machine for each figure.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts, the device cards, the trims, `main`, any other branch, any remote,
`~/Code/ms20-reference`, other repositories, the machine's settings, other users' processes. No
push, no merge, no download.

## Done when

- `docs/circuit/checks.md` tabulates every figure in scope, each with its verdict and every miss
  explained; each figure has a named test.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass.
- `docs/work/checks-report.md`: at most 40 lines of plain prose.

Commit as you go on your branch, `w/checks`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments. A miss is a finding to explain, not a failure to fix.
