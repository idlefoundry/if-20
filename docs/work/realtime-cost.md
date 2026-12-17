# Worker brief: the real-time cost prototype (deliverable 1 of docs/brief-realtime.md)

Written 2026-11-07 by the lead. One bounded task of at most a working day.

**On hold (D101), not started.** As written it would build a fourth real-time circuit solver: the owner
asked that no tooling the other emulators already have be built again, and a survey found three private
solver lines (the CA-72's `mna.rs`, the SY-1's `nodal.rs` with `eq.rs`, the TR-808's typed-parts pipeline
`tr808/src/{net,dc,ss,red,run,live,la,dev}.rs`) and none in plugin-kit. This brief is rewritten once the
owner decides where the shared solver lives.

## Read first

- `docs/brief-realtime.md` on branch `w/realtime` (read it from `~/Code/ms20-circuit-w-realtime/docs/`;
  do not edit it): the stage's goal, budgets and rules. This task is its deliverable 1, "the cost first".
- the shared-machine rules (the machine is shared; how to run ngspice; git).
- The `circuit-plugin` skill's `references/realtime-model.md`.
- The gold standard, the CA-72 (read only, with `git -C ~/Code/ca-72 show github/main:<path>`):
  `crates/ca72/src/mna.rs` (a small Newton nodal solver with ngspice's device equations),
  `crates/ca72/src/vcf.rs` (its filter in real time), `crates/ca72/src/unconverged.rs` (counting solves
  that stop at their cap), `crates/ca72/src/prof.rs` (a `prof` feature), `docs/circuit/numerics.md`.
  You may copy and adapt this code (the owner's, GPL-3.0-or-later).
- This repository's circuit as data: `crates/ms20-circuit` (`circuit::parts_with`, `Build`, `Trims`,
  `devices.rs`) and how the lab writes it as SPICE (`crates/ms20-lab/src/netlist.rs`, `models.rs`: the
  device equations to reproduce, the OA4558 macromodel, the CD4007, CD4069 and CD4011 subcircuits).

## The task and why

The CA-72 chose its numerical methods before it knew its CPU budget and spent days of exact work
ending 3.8 times over it. Here the cost comes first. Measure, on the Linux workstation, what the three costliest
paths of the MS-20's voice cost in real time, two ways each, so the lead can fix the methods and each
block's slice of the budget before the model is built.

The three paths, each at the calibrated default build (`Build::REFERENCE_2026_11_06` with
`Trims::REFERENCE_2026_11_06`) unless said:
1. **REV 1's filters**: the high-pass and low-pass (`Section::HighPass`, `Section::LowPass`), the
   Korg35 pair with their PEAK amplifiers and diode limiters, driven at the high-pass input as
   `examples/filter_drive.rs` drives them.
2. **REV 2's filters**: the same with `Build::REFERENCE_2026_11_06_REV2` (the KLM-307's LM13600 pair).
3. **EG2** (`Section::Eg2`), the CMOS envelope (IC22 a CD4007, IC23 a CD4069), with the D99 junction
   charge, under a note pattern as `examples/eg2_times.rs` plays it.

The two ways:
- **A. Device level** (the future Reference mode): a small allocation-free nodal solver built from the
  typed parts, with ngspice's equations for every device the three paths use (resistors, capacitors,
  diodes with junction charge, Gummel-Poon BJTs with their series resistances and charges, the JFET, MOS
  level 1 with the subcircuits' gate and pad charges, the OA4558 macromodel's tanh and softplus
  sources), Newton per step with junction limiting and an iteration cap that is counted. The filters at
  4x the 48 kHz rate (192 kHz); EG2 at 48 kHz with substeps around its switching. Choose the integrator
  (trapezoidal, or Gear order 2 as the reference uses) and say why.
- **B. Reduced** (the future HI mode), for the REV 1 low-pass with its PEAK amplifier at least, and for
  the others if time allows: the linear part solved once (a state-space or nodal K-method with the
  nonlinear elements as ports), Newton only on the nonlinear ports, the op-amp macromodel's 3 MHz pole
  replaced by an ideal amplifier with the same clamp where the circuit's behaviour allows (say what
  that drops).

## Done when

- A crate `crates/ms20` (library, no dependency on ngspice; it may depend on `ms20-circuit` for parts
  and device data) holding the solver(s) and the three paths in both ways (B for at least the REV 1
  low-pass), with unit tests: each device's analytic Jacobian against central differences; every
  iterative solve counts the times it stops at its cap and the tests require none on the scenarios
  below; every check fails on NaN and on short input.
- **A smoke comparison with ngspice for each path** (not the final fidelity, which is a later task):
  the REV 1 and REV 2 filters at LP 7 PEAK 7 driven as `filter_drive` drives them (drive 1), and EG2's
  diagnostic B note pattern (`scripts/calibration/reference-2026-11-06/jobs/eg2-diag.txt`), each against
  a fresh ngspice run made through `scripts/ngspice.sh` with `REQUIRE_NGSPICE=1`; report the largest
  differences (harmonics in dB for the filters, volts for EG2) for A and B.
- **The costs**, in microseconds per 48 kHz output sample (and the share of a core), for each path and
  way: release build, one thread, on the Linux workstation, under the timing lock held exclusively
  (`flock ~/.cache/daw-timing.lock`) at nice 19, `uptime` before and after, each figure the median of at
  least five runs of at least 2 s of audio, with the worst 256-frame block too. Also the counts of Newton
  iterations per sample.
- **`docs/realtime/cost.md`**: the table of costs against the brief's HI budget (one voice 13 to 18 %
  of a core at 256 frames, about 2.7 to 3.7 us per sample for the whole voice) and its Reference budget
  (about one core a voice); the lead will set each block's slice from it, so propose slices.
- **`docs/work/realtime-cost-report.md`**: at most 40 lines of plain prose: what was built, the
  evidence, what failed, the commits, and proposals.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test -p ms20` in debug (with `REQUIRE_NGSPICE=1` for any test that runs ngspice) pass.

## Rules

- **Commit as you go** on your branch; nothing left uncommitted at the end.
- **Don't touch** `docs/decisions.md`, `docs/work/STATUS.md`, `docs/brief*.md`, other branches, `main`,
  any remote, other repositories, the machine's settings or other users' processes. No push, no merge.
  Proposals go in your report.
- **The machine is shared:** `nice -n 19 ionice -c3`, `CARGO_BUILD_JOBS=4`, your own
  `CARGO_TARGET_DIR` (`~/.cache/target-ms20-realtime-cost`), ngspice only through `scripts/ngspice.sh`
  (four slots for the machine), timing only under the exclusive timing lock; kill only your own
  processes, by exact PID, after reading their command lines. Never spin a thread; open no audio device.
- **Don't read** `~/Code/DAW-v2`, `~/Code/daw-scratch` or `~/Code/daw-corpus-*`; no other emulations.
- **The stop rule, strictly:** three experiments in a row without an identified cause, or two hours on
  one failure, or anything outside this task: stop, commit, and write the report. Never answer a failure
  by loosening or tightening tolerances or by adding experiments.
- **Write plainly:** whole sentences, no run-together numbers or abbreviations, no invented acronyms.
- **No arbitrary time-chunking** of simulations or runs; the slots and the lock do the sharing.
