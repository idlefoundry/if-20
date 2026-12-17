# Task: real-time whole-voice assembly (`hi::voice::Voice`, REV 1 on `REFERENCE_2026_11_23`) (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation, from
the commit that adds this brief (after `bd2d6bb`, where the VCA optimisation, EG1/MG, and noise/mixer/ring-mod
lanes are all merged). The lead merges; you never push or merge.

## Context and owner decisions (2026-11-24)

All individual HI blocks are now verified and merged into `w/reference-2026-11-23-build`:
- Keyboard, trigger, portamento, VCO 1 & VCO 2 (`hi::keyboard`, `hi::trigger`, `hi::pitch`, `hi::total`,
  `hi::vco_core`, `hi::shapers`, `hi::pw`).
- EG1 and MG (`hi::eg1`, `hi::mg`, `hi::mg_prep`).
- EG2 (`hi::eg2`, `hi::eg2_hybrid`, `hi::eg2_events`, `hi::eg2_logic`).
- Noise source, ring modulator, and mixer (`hi::noise`, `hi::ring`, `hi::mixer`).
- REV 1 high-pass + joined low-pass and KLM-307 VCA (`hi::rev1`, optimised to 2.20 us default / 2.92 us LP 7 PEAK 7
  at 48 kHz, worst block 1.04 ms).

Owner decisions recorded for this lane:
1. **EG1 key-edge switching charge:** model Q20's switching charge at the key edges (as EG2's model does) so that
   both the fast-retrigger cost spike (0.44 us at 500 edges/s) and the 1.41 mV `all-0-retrigger-in-attack` contour
   shortfall are resolved (within 1.0 mV and within EG1's 0.15–0.20 us slice).
2. **MG grid start-up:** keep `mg::Grid::shared(&cal)` callable ahead of time off the audio thread (e.g. from a
   helper thread at plug-in load).
3. **Scope for first playable build:** REV 1 filter + KLM-307 VCA (`REFERENCE_2026_11_23` default; `REFERENCE_2026_11_06`
   also constructible as regression). REV 2 has no HI model yet and is out of scope here.

## In scope

1. **EG1 Q20 key-edge fix (`hi::eg1`):**
   - Model Q20's collector switching transient at key press/release (matching ngspice's ~3 us rise / ~10 us fall)
     so `all-0-retrigger-in-attack` drops below 1.0 mV aligned (update its test ceiling in `tests/eg1.rs` from 1.5 mV
     to 1.0 mV) and `eg1-fast-retriggers` drops to or near EG1's normal slice without regressing any other EG1 test
     (including `delay-10` <= 1.0 mV).
2. **Live modulation wiring and non-allocating `set_panel`:**
   - Extend `hi::total::Bus` (and `hi::pitch::PitchPath`) so `exp_control` responds live per sample to `mg_triangle`
     (through `pitch_mg_depth`) and `eg1_vco` (through `pitch_eg_depth`, with `eg1_vco`'s source resistance and the
     circuit's exact `Section::TotalModulation` transfers, checked against ngspice).
   - Ensure `PitchPath`, `Eg2` (`hi::eg2_hybrid::Envelope`), `Eg1`, `Mg`, `Mixer`, `Ring`, and `rev1::Path` all
     support live `set_panel(&Panel)` updates cleanly without per-sample audio-thread allocations (keep state
     continuous across knob turns, and make `PitchPath` accept MIDI note / key changes smoothly, supporting the
     measured 2026-11-23 range MIDI 21–91 as well as K-2 key indices 0–36).
   - Wire `Mixer::source_loads()` into `Shapers::set_saw_load` and `Ring::set_load`, and only enable `Shapers::watch`
     when `WaveformTwo::Ring` is selected so non-ring patches pay zero watching overhead.
   - Wire `Trigger` with the combined S-trigger load of EG1 and EG2, feeding both EG1 and EG2, with `eg2_out`
     feeding `rev1::Controls { eg2_vcf, to_vcf, eg2_vca }` and `mg_triangle` feeding `to_vcf` (checking exact node
     loading/scaling against `Section::HighPass`, `Section::LowPass`, and `crates/ms20-lab/src/voice.rs`).
3. **Whole-voice struct (`hi::voice::Voice`):**
   - Clean, plug-in-ready API in `crates/ms20/src/hi/voice.rs` (re-exported from `hi/mod.rs`):
     - `Voice::new(panel: &Panel, cal: &Calibration, rate: f64) -> Result<Self, String>` (plus a constructor or
       option for `NoiseSource::Reference` for deterministic ngspice tests, and pre-warmed `mg::Grid`).
     - `note_on(midi_note: u8)` / `key_on(key: usize)` and `note_off()` / `key_off()` (mono gate + CV).
     - `set_panel(&mut self, panel: &Panel) -> Result<(), String>` (marks/electrical panel updates without
       reallocation on steady parameter turns).
     - `step(&mut self) -> f64` (returns `SIGNAL OUT` in native volts) and `process_block(&mut self, out: &mut [f64])`
       with zero allocations and solver cap counting (`counters()`).
     - Check idle-voice behaviour (gate off, envelopes settled, no self-oscillation): stays quiet, finite, zero caps,
       no denormals.
4. **Whole-voice fidelity against ngspice (`crates/ms20/tests/voice_hi.rs`):**
   - Score whole-voice renders on `REFERENCE_2026_11_23` (REV 1 filter, KLM-307 VCA) against ngspice
     (`crates/ms20-lab/src/voice.rs` / `note.rs`) across representative patches:
     - Basic saw+saw note (VCO 1 + VCO 2, EG2 envelope on VCA, open filter): check fundamental pitch (cents),
       EG2/VCA envelope contour, and harmonics 1–20 (dB).
     - Resonant filter sweep (LP 7 PEAK 7 with EG2 modulating LP cutoff): check envelope timing and spectral shape /
       peak trajectory.
     - Modulation active (MG vibrato + filter mod, EG1 pitch envelope): check modulation depth/rate/contour against
       ngspice.
     - Noise + Ring patch (`WaveformOne::Noise` / `WaveformTwo::Ring`): check band spectra / harmonics against
       ngspice.
   - Compare pitch, contours, and audio separately (never raw sample subtraction across oscillator phase offsets).
   - Zero solver caps required; every new check seen failing with its feature broken.
   - Keep `REFERENCE_2026_11_06` filter checksum (`1f0123f56fe052db`) and VCO checksums (`4a019512263304ac`,
     `6863bf0a03156a04`) bit-identical.
5. **Whole-voice paced cost (`crates/ms20/examples/voice_cost.rs`, `scripts/realtime/bench_voice.sh`):**
   - Paced at 48 kHz, 256 and 128 frames, one thread, no audio device, under `~/.cache/daw-timing.lock` with
     `uptime` before and after, zero allocations, zero caps:
     - `default` (saw + saw, open filter, note played),
     - `resonant_mod` (LP 7 PEAK 7, EG2 -> filter & VCA, MG + EG1 active),
     - `heavy` (both PEAK 10, RING + NOISE + MG + EG1 + EG2 active),
     - `idle` (no key held, settled).
   - Report exact mean us/sample, on-CPU us/sample, and worst-block ms against the 48 kHz real-time deadline
     (5.33 ms at 256 frames, 2.67 ms at 128 frames) and the D113 budget.

## Out of scope

- REV 2 HI filter model.
- The CLAP plug-in crate itself (that is the next step right after this lane lands).
- Patchbay cables, ESP, sample-and-hold.
- `docs/decisions.md`, `docs/work/STATUS.md`, pushing, merging.

## Limits, checks, stopping, delivery

the shared-machine rules and `docs/brief-realtime.md` are binding.
- Sessions start at nice -8: check `nice` and run heavy work at nice 19 (`nice -n $((19 - $(nice)))`) under
  `ionice -c3`, with `CARGO_BUILD_JOBS=4`.
- Own small `CARGO_TARGET_DIR` (e.g. `~/.cache/ms20-voice-asm/target`), deleted at the end. Never use the
  worktree's `target/`.
- ngspice only through `plugin-kit-spice` or `scripts/ngspice.sh`. Timing only under `~/.cache/daw-timing.lock`.
- Kill only your own PIDs by exact PID after checking `ps -o pid,ppid,args -p PID`. Never `pkill -f`.
- Open no audio device, never spin at real-time priority, keep windows off the owner's screen.
- Never search `~/Code` broadly; never read, list or search `~/Code/DAW-v2`, `~/Code/daw-scratch` or
  `~/Code/daw-corpus-*`. `~/Code/ms20-reference` is read-only.
- SSH can drop: run long jobs detached (`nohup ... > log 2>&1 < /dev/null &`). Commit small steps as you go.
- Checks (debug on the Linux workstation): `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  and `REQUIRE_NGSPICE=1 cargo test -p ms20 -p ms20-circuit -p ms20-lab --no-fail-fast` (rerun any `run_cached` race
  test warm to confirm; note any load-guard failures). Every new check seen failing when its feature is broken.

Write and commit `docs/work/rt-voice-assembly-report.md`: the voice signal flow and loading/coupling details; the
EG1 Q20 key-edge fix (before/after contour and cost); whole-voice fidelity table against ngspice; paced whole-voice
cost table (256 and 128 frames, 48 kHz); the Rust API for the CLAP plug-in; open questions; commit hash, exact check
commands and results, and machines used.
