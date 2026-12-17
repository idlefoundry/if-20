# Worker brief: the whole voice from the typed sections, one note, timed, heard

Written 2026-10-07 by the lead for one worker (amended before it started: KLM-128's modules join
later). Read the shared-machine rules, `docs/brief.md`,
`docs/circuit/conventions.md`, `docs/decisions.md` (D17, D18, D20, D21) and
`docs/work/voice-first-run-report.md` first; they hold the project's rules, and this brief adds
to them.

## The task and why

The brief asks for the whole voice through ngspice early, so that the convergence study, the
reference set's size and the machine it runs on rest on a measured run. The archive's voice
never got there (D21). Every section of the voice is now typed data with the review's fixes, on
the data-sheet device models, each converging alone. Join them and run one note.

1. **The voice as wired** (`crates/ms20-lab`, beside `netlist.rs`): every section of the voice
   joined through its shared nets and the panel's normals with no cables patched (`panel.rs`;
   a jack has a normal only where the drawing draws one, D18), from ideal +15 V, -15 V and
   +18 V sources (D4, D11). In the voice: keyboard, VCO1, VCO2, ring, mixer, total modulation,
   high-pass, low-pass, VCA and output (with the headphone inputs' load, D17), EG1 with its
   distribution, EG2 and the modulation generator (all merged), and KLM-128's noise,
   sample-and-hold, modulation VCA and wheel as wired (unpatched) once another worker's branch
   `w/transcribe-aux` is merged into `main` (the lead will tell you; then merge `main` into your
   branch and add them). Until then, run without them and say so: of them, only the modulation
   VCA's control input loads the voice (one of EG1's distribution branches, through J15, which
   has no normal contact, D18). Not the supply and not the external signal processor (D4). The
   main output is the volume wiper (D17).
2. **One note** with the panel at the owner's manual's basic patch, or, if it gives none you can
   cite, the archive's `Controls::default()` in `git show 2c66ae6:crates/ms20-lab/src/blocks/
   voice.rs` (say which, and list every control's position): the operating point computed by
   ngspice with no `.ic`, the oscillators started by small current kicks after t = 0 (the pitch
   side's bench shows how, assumption A18), the key pressed after they have reached their steady
   swing (say when, from the waveforms), held 0.5 s, released, the run long enough for the
   release to fall 60 dB or 1.0 s after release, whichever is first.
3. **Solver options:** ngspice's defaults with Gear order 2 for this first run, and a maximum
   step of 2 us. Don't tighten anything to get past a failure; if it fails, report the time, the
   message, the element and the smallest steps (the bounded method of the first-run report:
   every run under a CPU limit, `ulimit -t`), and stop.
4. **Measure first, then run long:** a 5 ms and a 50 ms run, each with its CPU time and accepted
   step count; then the full note. Write `docs/circuit/timing.md`: the machine, `uptime` before
   and after, CPU seconds per second of audio, the step counts, the options.
5. **The audio:** the main output as a 96 kHz 32-bit float WAV (1.0 = 1 V), resampled from the
   simulation, and a listening copy with its DC removed and a short fade at each end, in
   `docs/work/voice/`; reuse the WAV and resampling code from the first run
   (`git show w/voice-first-run:crates/ms20-lab/src/audio.rs`). Measure the note's pitch, its
   envelope's attack, decay and release times at the output, and say what the archive's trims
   intended. A JSON beside it with every setting, the ngspice version and the machine.
6. **A command,** `cargo run -p ms20-lab --release -- note <out-dir>`, that does all of it, and a
   test that joins the voice and runs 5 ms (`REQUIRE_NGSPICE=1`; fails on NaN and short output).

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/circuit/assumptions.md` (the lead's), the
sections' parts (if one is wrong, say so in the report with the evidence; don't edit it),
`main`, any other branch, any remote, `~/Code/ms20-reference`, other repositories, the machine's
settings, other users' processes. No push, no merge, no download.

## The machine

Check `uptime` before each long run; if the Linux workstation's load is above 24, say so and wait. ngspice
only through `plugin-kit-spice`.

## Done when

- The voice joins and its 5 ms test passes.
- The note runs to its end without an error, or the failure is located (time, element, smallest
  steps, the block) under the bounded method.
- `docs/circuit/timing.md` holds the measured cost; the WAVs and their JSON are in
  `docs/work/voice/`.
- `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass in debug.
- `docs/work/voice-report.md`: at most 40 lines of plain prose: what was done, the evidence, the
  pitch and envelope measured, what failed, and the commits.

Commit as you go on your branch, `w/voice`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
