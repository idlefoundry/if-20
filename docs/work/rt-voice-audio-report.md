# Report: noise source, ring modulator, and mixer in real time (`w/rt-voice-audio`)

Worker report for `docs/work/rt-voice-audio.md`. Code in `crates/ms20/src/hi/noise.rs`,
`hi/ring.rs`, `hi/mixer.rs`, plus supporting hooks in `hi/shapers.rs`, `hi/vco_core.rs`, and
`hi/pitch.rs`. Tests in `crates/ms20/tests/noise.rs`, `tests/ring.rs`, `tests/mixer.rs`, and
`tests/saw_load.rs`; paced benchmark in `crates/ms20/examples/audio_cost.rs` and
`scripts/realtime/bench_audio.sh`. Machine: lab-linux (AMD Ryzen 7 7800X3D), ngspice 47 through
the slots, every run at nice 19 under `ionice -c3`. All models take a `Calibration` (default
`REFERENCE_2026_11_23`) and build from `cal.parts()` and panel laws; no part, trim, or card
changed.

## 1. The models

### Noise source (`hi::noise::Noise`)

- **Linearised section (`Linear::of`)**: builds the drawn `Section::Noise` network (Q14, Q15,
  PINK filter including the 2026-11-23 38.6 Hz pole `PinkPole`, WHITE output buffer) in
  `plugin-kit-circuit`, finds its DC operating point, and linearises it into 10 continuous-time
  eigenmodes from `noise_junction` to the native WHITE and PINK jack nodes.
- **Two sources (`Source`)**:
  - `Source::Reference`: steps the exact continuous-time modes on the lab's seeded 192 kHz
    band-limited Gaussian knots (`Knots`, `NOISE_SEED = 19_800_120`, `NOISE_RATE = 192_000.0`,
    `NOISE_STD_VOLTS = 3.5e-3`, 63-tap Hann-windowed sinc) for sample-by-sample comparison
    against ngspice.
  - `Source::White`: drives the modes with a zero-order-held white Gaussian source (`Gauss`)
    and a short 9-tap FIR (`FIR_HALF = 4`) per output that compensates the hold roll-off so
    octave-band spectra match the continuous circuit at both 48 kHz and 96 kHz within 0.17 dB.
- VCO 1's `WaveformOne::Noise` position routes the WHITE output directly into the mixer's
  VCO 1 input.

### Ring modulator (`hi::ring::Ring`)

- **Device-level characterisation (`Character::of`)**: characterises the drawn `Section::Ring`
  CD4011 NAND network from the calibration's parts using `plugin-kit-circuit`:
  - Four switching thresholds (each of `pulse_drive` and `vco2_comparator` with the other low or
    high) found by bisection on the network's DC solve.
  - Eight propagation delays (rising and falling for each input/state pair) from device-level
    transient runs.
  - Output high and low voltage levels solved directly from the output inverter's level-1 MOS
    equations against the connected mixer load (`set_load`), with no iterative runtime solve.
- **Runtime edge placement**: `Shapers::watch` records sub-sample crossings of the two ring
  thresholds from the comparator's closed-form waveform (solving only when a watched level lies
  within the piece; VCO renders stay bit-identical). `Ring::step` orders crossings from both
  VCOs, applies the characterised propagation delays, and emits band-limited steps via
  `Blep::step_fast` (zero allocations, zero iterative solves at audio rate).

### Mixer (`hi::mixer::Mixer`) and coupling to HPF and VCOs

- **Closed-form one-state network**: models SW-1, SW-4, both LEVEL potentiometers (through each
  build's measured tapers on 2026-11-23 and drawing tapers on 2026-11-06), and IC8.a as an
  exact one-state linear network in closed form, stepped by the trapezoidal rule with zero
  allocations and `set_panel` preserving state cleanly.
- **Coupling with the high-pass filter input**: checked directly against the full high-pass
  input stage in `tests/mixer.rs`. Replacing the full high-pass input with R100 and R104 alone
  changes the transfer by at most **9.73e-9 dB** across 10 Hz to 20 kHz, so the mixer and
  high-pass filter do **not** need to be solved jointly; `Mixer` simply includes the high-pass
  input load (`R100 || R104`) and feeds the HI filter block directly.
- **Coupling back to the VCOs**: `Mixer::source_loads()` returns the input conductance seen by
  VCO 1 and VCO 2 (which depends on waveform switch and LEVEL setting). Passing that conductance
  to `Shapers::set_saw_load` and `Ring::set_load` keeps the saw outputs within 0.0056 dB of
  ngspice (versus 0.033 dB unloaded) and the ring levels within 0.1 uV.

## 2. Fidelity against ngspice

All tests run on both `REFERENCE_2026_11_23` and `REFERENCE_2026_11_06`. No iterative runtime
solve is used in `Noise`, `Ring`, or `Mixer` (zero solver caps); `Shapers::set_saw_load`'s
analytic Jacobian matches central differences in unit tests.

### Noise (`tests/noise.rs`, 7/7 passing)

| Measure | Bound | 2026-11-23 | 2026-11-06 |
|---|---|---|---|
| Seeded `Knots` vs lab `noise_voltage` (579 knots) | exact | 5.20e-18 V | 5.20e-18 V |
| Linearised section vs ngspice AC (10 Hz to 30 kHz) | 0.01 dB, 0.1 deg | 7.90e-4 dB, 2.11e-3 deg | 7.90e-4 dB, 2.11e-3 deg |
| Playing source (`White`) density, WHITE (48 / 96 kHz) | 0.5 dB | 0.016 / 0.015 dB | 0.016 / 0.015 dB |
| Playing source (`White`) density, PINK (48 / 96 kHz) | 0.5 dB | 0.151 / 0.164 dB | 0.152 / 0.164 dB |
| Playing source 2M-sample octave bands, 31 Hz to 16 kHz (48 / 96 kHz) | 0.5 dB | WHITE 0.209 / 0.209 dB; PINK 0.191 / 0.173 dB | WHITE 0.209 / 0.209 dB; PINK 0.187 / 0.170 dB |
| Reference source sample-by-sample residual (48 & 192 kHz) | reported | WHITE -55.6 dB (-74.4 dB in-band), bands 0.0003 dB; PINK -45.3 dB (-76.4 dB in-band), bands 0.0235 dB | WHITE -55.6 dB (-74.4 dB in-band), bands 0.0003 dB; PINK -45.2 dB (-76.4 dB in-band), bands 0.0235 dB |

### Ring modulator (`tests/ring.rs`, 5/5 passing)

| Measure | Bound | 2026-11-23 | 2026-11-06 |
|---|---|---|---|
| Four switching thresholds vs ngspice DC | 5 uV | <= 5 uV (e.g. 7.471865 vs 7.471860 V) | <= 5 uV |
| Output high/low levels at 0, 10.18–12.0 uS, and 20 uS loads | 0.1 uV | <= 0.1 uV (exact to 7 digits) | <= 0.1 uV |
| Eight propagation delays vs ngspice transient | 1.5 ns | <= 1.30 ns (52.85–68.93 ns vs 53.76–70.23 ns) | <= 1.30 ns |
| Harmonics 1–20 (5 interval pairs, 110 & 440 Hz, 48 & 192 kHz) | 0.05 dB | **0.0016 dB** worst | **0.0016 dB** worst |

### Mixer and saw load (`tests/mixer.rs`, 7/7; `tests/saw_load.rs`, 2/2)

| Measure | Bound | 2026-11-23 | 2026-11-06 |
|---|---|---|---|
| DC transfers across waveform/LEVEL combinations | 4 sig. digits | <= 6.95e-11 of span | <= 6.95e-11 of span |
| LEVEL taper marks 0, 5, 10 at 1001 Hz vs ngspice | 0.01 dB | exact to 0.0001 dB (-126.0210, -24.0362, -9.5427 dB) | exact to 0.0001 dB (-126.0210, -27.5716 / -14.8076, -9.5427 dB) |
| Continuous equations vs ngspice AC (10 Hz to 20 kHz) | 0.01 dB, 0.1 deg | 1.20e-8 dB, 6.91e-8 deg | 1.20e-8 dB, 6.91e-8 deg |
| Discrete mixer at 192 kHz (4x) vs ngspice AC (10 Hz to 20 kHz) | 0.01 dB, 0.1 deg | **0.00024 dB, 0.0572 deg** | **0.00024 dB, 0.0572 deg** |
| Discrete mixer at 48 kHz (1x) vs ngspice AC (bounded shortfall) | recorded | 0.02213 dB, 2.8327 deg (trapezoidal frequency warping near 20 kHz) | 0.02213 dB, 2.8327 deg |
| Whole HPF input vs R100/R104 load equivalence | — | 9.73e-9 dB | 9.73e-9 dB |
| VCO 1 & VCO 2 saw with `set_saw_load` (150 kohm) | — | <= 0.0056 dB (vs 0.0331 dB unloaded) | <= 0.0056 dB (vs 0.0331 dB unloaded) |

VCO checksums remain bit-identical (`4a019512263304ac` on 2026-11-23, `6863bf0a03156a04` on
2026-11-06).

## 3. Cost

`examples/audio_cost.rs` via `scripts/realtime/bench_audio.sh`: paced at 48 kHz, three runs per
case, one thread, no audio device, under the exclusive timing lock (`~/.cache/daw-timing.lock`).
`uptime` on the Linux workstation: load 11.7 -> 8.1 during the 2026-11-23 run and 9.1 -> 5.0 during 2026-11-06.
Least of three runs (us per 48 kHz sample), zero allocations in every timed block:

| Case | 2026-11-23 wall / CPU (us) | 2026-11-06 wall / CPU (us) | Slice (us) |
|---|---|---|---|
| `noise-white` (playing source) | **0.055** / 0.061 | **0.050** / 0.057 | 0.10 |
| `noise-reference` (192 kHz knots, lab comparison only) | 0.220 / 0.227 | 0.212 / 0.217 | — |
| `ring-slow` | **0.020** / 0.028 | **0.018** / 0.025 | 0.20 |
| `ring-fast` | **0.114** / 0.120 | **0.116** / 0.121 | 0.20 |
| `mixer-four` (192 kHz / 4x) | **0.025** / 0.032 | **0.026** / 0.033 | 0.10 |
| `mixer-host` (48 kHz / 1x) | **0.0063** / 0.0137 | **0.0069** / 0.0142 | 0.10 |
| `shapers-ring-top-c` (baseline shapers without watching) | 1.520 / 1.517 | 1.580 / 1.568 | — |
| `shapers-ring-top-c-watch` (shapers with ring threshold watching) | 1.712 / 1.708 | 1.671 / 1.667 | — |

Every block meets its CPU slice on both builds. Running the mixer at 4x (`mixer-four`, 0.025 us
wall / 0.032 us CPU) clears the 0.01 dB / 0.1 deg criterion to 20 kHz while using only a quarter
of the 0.10 us slice; watching the ring thresholds adds ~0.09–0.19 us at top C (and far less at
musical pitches) when RING is active.

## 4. Interface for the voice lane

```rust
use ms20::hi::{
    mixer::Mixer,
    noise::{Noise, Source as NoiseSource},
    pitch::PitchPath,
    ring::Ring,
};

// Noise (Source::White for real-time play; Source::Reference for ngspice parity):
let mut noise = Noise::new(&cal, rate, NoiseSource::White)?;
noise.start();
let [white, pink] = noise.step();

// Ring modulator:
let mut ring = Ring::new(&cal, rate)?;
// Wire threshold watching onto both VCO shapers via PitchPath::shapers_mut():
if let Some(shapers) = pitch.shapers_mut() {
    shapers[0].watch(ring.thresholds(0));
    shapers[1].watch(ring.thresholds(1));
}
ring.start(vco1_comp, vco2_comp);
// Per sample, after stepping VCOs:
let ring_out = ring.step(shapers[0].crossings(), shapers[1].crossings());

// Mixer (at 4x for 0.00024 dB / 0.057 deg to 20 kHz, or at host rate):
let mut mixer = Mixer::new(&cal, &panel, rate)?;
let [load1, load2] = mixer.source_loads(); // apply to Shapers::set_saw_load and Ring::set_load
mixer.set_panel(&panel)?;                  // updates waveforms & LEVELs without allocation or state reset
let filter_in = mixer.step(vco1_or_white, vco2_or_ring);
```

## 5. Questions for the owner or lead

- **Mixer rate in the voice:** running `Mixer` at 4x (`mixer-four`, ~0.025 us/sample) eliminates
  the 48 kHz trapezoidal phase warping (0.057 deg vs 2.83 deg at 20 kHz) and still sits at a
  quarter of its 0.10 us slice, or the voice can run it at host rate (~0.006 us) when HI runs
  at 2x/4x via its existing interpolator. Recommendation: run `Mixer` at the voice's filter
  input rate (4x or 2x as convenient for the voice loop; 4x is already 0.025 us).

## 6. Checks

- **Machine:** Linux workstation (AMD Ryzen 7 7800X3D), ngspice 47 through the slots, nice 19 under
  `ionice -c3`.
- **Tested commit:** `78c133e` (this commit adds only `docs/work/rt-voice-audio-report.md`).
- **`cargo fmt --all -- --check`:** passed.
- **`cargo clippy --workspace --all-targets -- -D warnings`:** passed.
- **`REQUIRE_NGSPICE=1 cargo test -p ms20 -p ms20-circuit -p ms20-lab --no-fail-fast`:**
  **380 passed, 0 failed, 1 ignored** (exit 0; no load-guard failures, no cache races).
- **Break verification:** new tests (`mixer` state preservation and ring load, `saw_load`
  Jacobian vs central differences, `Blep::step_fast`, ring thresholds/delays/harmonics, noise
  spectra/residuals) were each confirmed failing when their feature was intentionally broken,
  then reverted.
