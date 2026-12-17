# Task: EG1 and the MG in real time (worker brief)

Branch `w/rt-voice-eg1-mg`, worktree `~/Code/ms20-circuit-w-rt-voice-eg1-mg` on the Linux workstation, from `1aface4` on
`w/reference-2026-11-23-build` (the reference-build line with `w/realtime`, `w/rt-vco-hi-2` and the KLM-307 VCA;
`ms20::calibration::DEFAULT` is `REFERENCE_2026_11_23`). The lead merges; you never push or merge.

## Why (the owner, 2026-11-24)

The owner wants to play the model as a plug-in. Asked whether to build a listening plug-in now with stand-ins for
the blocks that have no real-time model, they chose **to finish the voice first**: EG1, the MG, the noise source,
the mixer and the ring modulator get real HI models held to ngspice, then the whole voice is assembled, then a
private test plug-in plays it on `REFERENCE_2026_11_23` only. This lane is EG1 and the MG. A parallel lane
(`w/rt-voice-audio`, brief `docs/work/rt-voice-audio.md` on its branch) does the noise source, the mixer and the
ring modulator; don't touch those.

## Read first

- the shared-machine rules and `docs/brief-realtime.md` (binding: faithful device-level models where the circuit is
  nonlinear, the exact discrete equivalent where it's linear, scored against ngspice, cost first, the budgets
  and scenarios);
- D108 and the EG2 records (D110, D111) in `docs/decisions.md`, and `docs/realtime/eg2-hi.md`: EG2's HI model is
  the closest precedent (CMOS switching, events within a sample, counted caps);
- `crates/ms20/src/hi/eg2*.rs`, `hi/trigger.rs`, `hi/total.rs` (the total modulation already takes `mg_triangle`
  and `eg1_vco` as inputs, held at 0 V today), `calibration.rs`;
- the transcription's `Section::Eg1` and `Section::ModulationGenerator` parts (`crates/ms20-circuit`), and the
  jacks they reach in `crates/ms20-lab/src/patches.rs` (EG1 OUT, EG1 REVERSE OUT, `eg1_vco`, `mg_triangle`,
  `mg_pulse`, the trigger);
- `docs/work/reference-2026-11-23-build-report.md` and the round-2 report for what the 2026-11-23 build changed
  in these blocks (EG1 timing parts DELAY 1.21M, EG1 ATK 1.87M, EG1 REL 2.10M; the measured tapers; MG FREQ mark 0
  at 0.0929 Hz; `eg1_vco = EG1 OUT − 5 V`).

## In scope

1. **EG1** (DELAY, ATTACK, RELEASE), from the trigger and gate as the keyboard drives them, with every output the
   jacks and the internal paths reach (EG1 OUT, EG1 REVERSE OUT, `eg1_vco` into the total modulation, the
   modulation VCA's control node if it is in the section). Device-level where the circuit switches or is
   nonlinear; events (delay end, attack end, release start) within one sample, sub-sample timed as EG2's are.
2. **The MG** (FREQUENCY, WAVEFORM): triangle-to-sawtooth and the pulse output, at their native levels, with the
   rate law through the parts (the 2026-11-23 taper, mark 0 included).
3. **Both take a `Calibration`** and build from `cal.parts()` / the panel through the laws, as the other HI models
   do; both builds selectable, `REFERENCE_2026_11_23` the default.
4. **Fidelity against ngspice** on `REFERENCE_2026_11_23`, and on `REFERENCE_2026_11_06` as a regression: contours
   within **1 mV** and times within **0.1 %**, per the real-time brief; EG1 at its extreme times and at marks 0, 5
   and 10 of each control, short and long gates, retrigger during attack and release; the MG at FREQUENCY marks 0,
   5, 10 and WAVEFORM marks 0, 5, 10 (period, shape, levels). Analytic Jacobians checked against central
   differences; every iterative solve counts its caps and the tests require none.
5. **Cost**, paced, under the exclusive timing lock with `uptime` before and after: slices of **0.15 µs a 48 kHz
   sample for EG1 (0.2 acceptable)** and **0.1 µs for the MG**. If a slice can't be met faithfully, stop with
   options; that's the owner's decision.

## Out of scope

- Wiring EG1 and the MG into the pitch path, the filters or a voice: the assembly is the next lane. Give it a
  clean interface (construct from panel and calibration; `step` per sample with key gate/trigger in; outputs at
  the named nodes; a panel change applied without reallocation).
- The noise source, the mixer, the ring modulator, REV 2's filters, the plug-in, the patch panel's cables, sample
  and hold, the modulation VCA's audio path.
- `docs/decisions.md`, `docs/work/STATUS.md`, the listening page, pushing and merging.

## Limits, checks, stopping, delivery

the shared-machine rules and the real-time brief's rules are binding.

- nice 19 under `ionice -c3`, `CARGO_BUILD_JOBS=4`, your own small `CARGO_TARGET_DIR`, deleted at the end. The
  machine is busy (load often above 30); be patient, don't raise priority.
- ngspice only through the slots (`plugin-kit-spice` or `scripts/ngspice.sh`). Timing under the timing lock. Kill
  only your own PIDs, by exact PID after reading the command line. Open no audio device, never spin at real-time
  priority, keep windows off the owner's screen.
- Never search `~/Code` broadly; never read, list or search `~/Code/DAW-v2`, `~/Code/daw-scratch` or
  `~/Code/daw-corpus-*`. `~/Code/ms20-reference` is read-only.
- SSH can drop: run anything longer than a few minutes detached with `nohup` and a log.
- Commit early and often (small commits), so an interrupted session loses nothing.
- Don't leave wait loops running when you finish.
- Checks: `cargo fmt --all -- --check`, clippy `-D warnings`, and `REQUIRE_NGSPICE=1 cargo test` in debug for
  `ms20`, `ms20-circuit` and `ms20-lab`. Report which tests failed only on the load guard
  (`native_chain_round_trip…` fails when the load is above 24).
- Every new check must be seen failing with its feature broken.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure: stop that part and
  write it up.

Write `docs/work/rt-voice-eg1-mg-report.md`: each model's structure; the fidelity figures against ngspice on both
builds, each pass or bounded shortfall with its ceiling; cost against the slices; the interface the voice lane
will use; questions. Finish with the commit hash, the exact check commands and their results, and the machines
used.
