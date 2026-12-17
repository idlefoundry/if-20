# Task: the noise source, the mixer and the ring modulator in real time (worker brief)

Branch `w/rt-voice-audio`, worktree `~/Code/ms20-circuit-w-rt-voice-audio` on the Linux workstation, from `1aface4` on
`w/reference-2026-11-23-build` (the reference-build line with `w/realtime`, `w/rt-vco-hi-2` and the KLM-307 VCA;
`ms20::calibration::DEFAULT` is `REFERENCE_2026_11_23`). The lead merges; you never push or merge.

## Why (the owner, 2026-11-24)

The owner wants to play the model as a plug-in. Asked whether to build a listening plug-in now with stand-ins for
the blocks that have no real-time model, they chose **to finish the voice first**: EG1, the MG, the noise source,
the mixer and the ring modulator get real HI models held to ngspice, then the whole voice is assembled, then a
private test plug-in plays it on `REFERENCE_2026_11_23` only. This lane is the noise source, the mixer and the
ring modulator. A parallel lane (`w/rt-voice-eg1-mg`, brief `docs/work/rt-voice-eg1-mg.md` on its branch) does EG1
and the MG; don't touch those.

## Read first

- the shared-machine rules and `docs/brief-realtime.md` (binding: faithful device-level models where the circuit is
  nonlinear, the exact discrete equivalent where it's linear, scored against ngspice, cost first, the budgets
  and scenarios);
- D108 and the VCO records in `docs/decisions.md`; `docs/realtime/rt-vco-hi-2/` and
  `docs/work/reference-2026-11-23-vco-merge-report.md` (what the VCO models output, and at which nodes);
- `crates/ms20/src/hi/vco_core.rs`, `hi/shapers.rs`, `hi/lin.rs`, `hi/rev1.rs` (the HI filter block's input, which
  the mixer drives), `calibration.rs`;
- the transcription's `Section::Noise`, `Section::Ring` and `Section::Mixer` parts (`crates/ms20-circuit`), the
  jacks they reach in `crates/ms20-lab/src/patches.rs`, and `crates/ms20-lab/src/aux.rs`: the reference's noise is
  a seeded, band-limited Gaussian voltage (`noise_voltage`, `NOISE_SEED`, `NOISE_RATE`) feeding the drawn noise
  circuit, so a real-time model can use the same generator and be compared sample by sample, not only in bands;
- `docs/work/reference-2026-11-23-build-report.md` and the round-2 report for what the 2026-11-23 build changed in
  these blocks (the PINK pole at 38.6 Hz, `PinkPole`; the measured VCO LEVEL tapers; the VCO 2 pulse refit).

## In scope

1. **The noise source**: WHITE and PINK at their native levels and the nodes the jacks reach, and VCO 1's NOISE
   waveform position (`WaveformOne::Noise`) routing it to VCO 1's output. Its spectra within **0.5 dB in octave
   bands, 31 Hz to 16 kHz**; with the reference's generator, also sample by sample, and say how close.
2. **The ring modulator**: VCO 2's RING waveform from VCO 1 and VCO 2 as the circuit draws it, device-level where
   nonlinear. Harmonics 1 to 20 within **0.05 dB** at the VCOs' own levels, at several interval pairs.
3. **The mixer**: VCO 1 LEVEL and VCO 2 LEVEL into the filters' input, with its load as the HI filter block sees it
   (check whether the mixer and the high-pass input must be solved together, as the VCA had to be with the
   low-pass; if so, say so and how you handled it). Linear parts exact: **0.01 dB and 0.1 degree, 10 Hz to 20
   kHz**, DC transfers to four significant digits; the LEVEL laws through the 2026-11-23 tapers at marks 0, 5, 10.
4. **All take a `Calibration`** and build from its parts and the panel through the laws, as the other HI models
   do; both builds selectable, `REFERENCE_2026_11_23` the default. Fidelity on `REFERENCE_2026_11_23`, and on
   `REFERENCE_2026_11_06` as a regression. Analytic Jacobians checked against central differences; every
   iterative solve counts its caps and the tests require none.
5. **Cost**, paced, under the exclusive timing lock with `uptime` before and after: slices of **0.1 µs a 48 kHz
   sample for the noise source, 0.2 µs for the ring modulator and 0.1 µs for the mixer**. If a slice can't be met
   faithfully, stop with options; that's the owner's decision.

## Out of scope

- Assembling the voice: that's the next lane. Give it a clean interface (construct from panel and calibration;
  `step` per sample from the VCO outputs; outputs at the named nodes; a panel change applied without
  reallocation).
- EG1, the MG, REV 2's filters, the plug-in, the patch panel's cables, the external signal processor, sample and
  hold.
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

Write `docs/work/rt-voice-audio-report.md`: each model's structure; the fidelity figures against ngspice on both
builds, each pass or bounded shortfall with its ceiling; cost against the slices; the interface the voice lane
will use; questions. Finish with the commit hash, the exact check commands and their results, and the machines
used.
