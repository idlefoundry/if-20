# Worker brief: the whole voice through ngspice, from ideal rails, timed

Written 2026-10-06 by the lead for one worker. Read the shared-machine rules and `docs/brief.md` first;
they hold the project's rules, and this brief adds to them.

## The task and why

The brief asks for the whole voice through ngspice on day one, so that everything after it
(the convergence study, the reference set's size, the machine it runs on) rests on a measured
run. An earlier attempt's per-block netlist builders exist, read-only, in
`~/Code/ms20-reference/crates/daw-ms20-lab/src/`. They assemble the voice in `voice.rs`, but
from a 120 V mains supply through the transformer, with tolerances tightened far past need, and
that voice never got past 4 ms. Your job is to get that voice running here from ideal rails.

1. **Port the builders into `crates/ms20-lab`**, under a `blocks` module, on
   `plugin-kit-spice` (`Ngspice::find`, `Ngspice::run`, `for_test`; read the crate in
   `~/.cargo/git/checkouts/plugin-kit-*/15e79be/crates/plugin-kit-spice/src/lib.rs`) instead of
   the archive's `daw-spice` and its private runner. The files: `net.rs`, `devices.rs`,
   `logic.rs`, `keyboard.rs`, `vco.rs`, `waveforms.rs`, `ring.rs`, `filters.rs`, `vca.rs`,
   `phones.rs` if `vca.rs` needs it, `envelopes.rs`, `modulation.rs`, `aux_vca.rs`, `noise.rs`,
   `sample_hold.rs`, `panel.rs` and `voice.rs`; take from `measure.rs` only what the builders
   call. Leave behind `power.rs`, `esp.rs`, the `src/bin/` programs and the reference, export,
   digest and alignment code.
   - **Change no part, value or connection.** Keep every designator. This task moves the
     transcription; it does not review it. If you find a defect, note it in your report.
     One exception: **R169 is 43K, as printed** on the drawing. The archive's code defaults it
     to 4.3k (`envelopes.rs`), a deviation nobody approved; keep 4.3k only as a named
     alternative, not the default.
   - Known from the archive's reviews, for your report rather than for fixing here: the VCO
     reset transistors peaked at 0.55 A and 0.26 A against ratings of 100 and 200 mA
     (`docs/ms20/review.md` lines 888 to 890), which suggests a model or set-up fault where
     ngspice may struggle; the op-amps are single-pole macros; several device models miss
     their data sheets (`docs/ms20/review-transcription.md` lines 835 to 845).
   - Take out of the voice: the supply block (replace it with ideal sources, `+15 V` on `vp`
     and `-15 V` on `vn`, ground `0`), the assumed board loads that stood in for the supply's
     load, and the external signal processor. Keep the filtered rail the filters share (R110
     470 ohm from -15 V and C25 220 uF), which is on the drawing beside them.
   - Drop the archive's global `.options` line from `Net::new`; the options go in one place
     you choose for the run (below).
2. **Run the voice once.** One note with the archive's `Controls::default()` and its trims: the
   key pressed 20 ms after the start, held 0.5 s, released, 1.0 s simulated in all. Start from a
   settled operating point: let ngspice compute the operating point (no `uic`), and give any
   oscillator that sits on an unstable point a start with an `.ic` on its timing capacitor, as
   the TR-808 did for its metal bank (`<tr808-lab>/docs/decisions.md` D13). Don't
   simulate power-on.
   - Solver options: start from the TR-808's choice (`method=gear maxord=2 reltol=1e-5
     trtol=0.1`, a maximum step `tmax` of 2 us; its D21), and ngspice's defaults otherwise. The
     convergence study comes later; don't tune options now, and never tighten them to get past
     a failure.
   - Write the main output (the VCA's output stage, unloaded beyond what the drawing puts on it;
     say what you chose) as a 96 kHz 32-bit float WAV, 1.0 = 1 V, resampled from the
     simulation, plus a copy with its DC removed for listening. Save the netlist beside it.
3. **Measure its cost** and write `docs/circuit/timing.md`: the machine, the load (`uptime`
   before and after), ngspice's own reported time, the wall time, CPU seconds per second of
   audio, the options, the step count if ngspice reports it, and the note's pitch measured from
   the output against what the archive's trims intend.
4. **A short convergence test per block** (a few milliseconds each) and one for the voice,
   under `crates/ms20-lab/tests/`, using `for_test` so they skip without ngspice unless
   `REQUIRE_NGSPICE=1`. Cache nothing yet.
5. **A command,** `cargo run -p ms20-lab --release -- voice <out-dir>`, that writes the netlist,
   runs it and writes the WAVs and a small JSON of the settings, the ngspice version and the
   machine. Every run gets its own work directory.

If the voice fails to converge, find where: the time, the message, and which block (run the
blocks alone and in pairs: keyboard and VCOs, VCOs and mixer, mixer and filters, filters and
VCA, with the envelopes and the modulation generator). The archive found that the high-pass
filter, low-pass filter and modulation generator coupled together failed; if you meet it,
characterise it in the report and stop under the stop rule rather than experimenting on.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md` (the lead's), `crates/ms20-circuit`, `main`, any other
branch, any remote, `~/Code/ms20-reference` (read only), other repositories, the machine's
settings, other users' processes. No push, no merge, no download beyond what `cargo` fetches
for the locked dependencies. Run on the Linux workstation only.

## The machine

You run at nice 19 (check with `nice`; if it says less, stop and say so). Builds with
`CARGO_BUILD_JOBS=4` under `ionice -c3`; your worktree's own `target`. ngspice only through
`plugin-kit-spice` (it takes one of the machine's four slots and the timing lock). Run `uptime`
before each long run; if the load is above 24, wait for it to fall (check every few minutes)
rather than adding to it, and say so in the report.

## Done when

- The voice's note runs to 1.0 s without an error, or the failure is located to a block and a
  time with its message (evidence: `docs/circuit/timing.md`, or your report).
- `docs/circuit/timing.md` holds the measured cost.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test -p ms20-lab` pass in debug.
- The WAVs and netlist of the run are in `docs/work/voice-first-run/` (not under
  `docs/circuit/reference/`; this is not a reference).
- `docs/work/voice-first-run-report.md`: at most 40 lines of plain prose: what was done, the
  evidence, what failed, the defects you noticed in the builders, and the commits.

Commit as you go on your branch, `w/voice-first-run`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
