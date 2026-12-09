# SPICE-to-neural correction of the HI filters and the ESP

An experiment, on branch `exp/if20-spice-neural-calibration`: a small, causal, bounded residual
corrector after each real-time block, trained against ngspice 47 on the lab's own benches, and
judged once on a frozen holdout of corners training never saw. It is **not wired into the
plug-in's voice**; whether it should be is the owner's decision (see "What it does not do").

## What was built

| Piece | Where |
|---|---|
| Dataset generator (ngspice 47 through `plugin-kit-spice`, beside the real-time model fed the same 48 kHz stimulus) | `crates/ms20/examples/spice_neural_dataset.rs` |
| The corrector in Rust (`#![deny(unsafe_code)]`, as the workspace's lints also require), no allocation after construction | `crates/ms20/src/hi/neural.rs`, weights in `neural_weights.rs` (generated) |
| Allocation, rest and abuse tests | `crates/ms20/tests/hi_neural.rs` |
| Rendering and benchmarking | `crates/ms20/examples/spice_neural_verify.rs` |
| Python reference (float64, per sample), training, export, scoring, listening page | `scripts/spice-neural/` |

Four correctors: REV 1 (Korg35) at SIGNAL OUT, REV 2 (LM13600, `Filters::Klm307`) at SIGNAL OUT,
the ESP's amplifier output and the ESP's band-pass output. Each block is the shipped model as it
is: `hi::rev1::Path` and `hi::rev2::Path` at `Rate::Hi` with `Calibration::REFERENCE_2026_11_23`,
and `Esp` with `C5::Drawing`, all at a 48 kHz host.

### The corrector

```text
y[n] = rt[n] + B isru(r[n] / B)                          B = 1 V, isru(v) = v / sqrt(1 + v^2)
r[n] = sum_j a_j rt[n-j] + sum_j b_j x[n-L-j] + g MLP(rt[n]/4, rt[n-1]/4, x[n-L]/2)
```

`rt` is the block's real-time output, `x` its input, `L` the block's latency at 48 kHz (63 samples
for REV 1, 42 for REV 2, 0 for the ESP). The 16 + 16 taps and the gain `g` come from a hypernet of
the block's four knobs (4 to 16 to 16 to 33, `tanh`), evaluated only when a knob moves; the
per-sample part is the two 16-tap filters and an 8-unit `isru` network whose output is exactly
zero at rest. The correction is bounded by `B`, inputs are limited to 1000 V and a NaN input is
read as 0, so the corrector can never add more than 1 V to the block's output. It corrects only at
a 48 kHz host and the HI rate it was trained with; anywhere else `NeuralPath` is the model itself.

## Dataset and frozen holdout

ngspice 47 on omarchy, through `plugin-kit-spice` (its four machine-wide slots, nice 19), 69
corners of 0.2 s each at 48 kHz (20 ms of silence, a 4 ms fade-in, then saw, square, chord, noise,
a sweep or a kick):

- **Train:** 52 corners (20 for each filter: a low-pass grid of cutoff 0.25, 0.55 and 0.85 by peak
  0, 0.6, 0.85 and 1.0, four high-pass and four mixed settings; 12 for the ESP).
- **Frozen holdout:** 17 corners (6 for each filter, 5 for the ESP) at knob settings, stimulus
  frequencies, levels and noise seeds absent from training: low-pass mid resonance, screaming
  (peak 0.93, 1.6 V), self-oscillation rung by a kick, dark and hot (1.8 V), high-pass peak, both
  resonances on noise; ESP default, hot clipping, clipping on noise, a mid sweep, a dark square.
- **Holdout manifest SHA-256:** `8897096b8f5b6e4d1243708470d8ab1253929d6c9ceca7c67095d3b60281df58`,
  recomputed by the scorer before scoring.

The corrector's target is ngspice's output (interpolated to 384 kHz, then decimated to 48 kHz)
delayed by the block's latency, so the corrected output lines up with the uncorrected one.

## Training

Float64 PyTorch, Adam at 2e-3, 3000 steps, gradient clipping at 1, best of two seeds. Three
training corners per block are held back as validation to choose the step and the seed; the
untrained corrector (exactly the analytical block) is a candidate, so a corrector that never beats
the analytical block on validation ships as the identity. The loss:

- per-corner ESR in decades, averaged over the corners whose analytical output is already within
  -6 dB ESR of ngspice. Most corners are at -20 to -45 dB already; a plain mean ESR was dominated
  by four self-oscillating corners and taught the corrector to shrink its output;
- 0.5 times a multi-resolution log-magnitude STFT (256, 1024 and 4096 points) over every corner.
  Self-oscillating corners, whose oscillation runs free of the input and so cannot be compared
  sample by sample, are judged on the spectrum only;
- 1e-3 times an L2 penalty on the hypernet's taps.

The training ran on omarchy's CPU (nice 15, three threads, about 3.5 minutes per block and seed).
The planned Colab GPU session was refused all night (the account's concurrent-session limit was
held by other sessions; no Colab compute was used for this track).

| Block | Validation loss, analytical | Validation loss, corrected | Chosen step | Result |
|---|---:|---:|---:|---|
| REV 1 | -2.534 | -2.870 | 2800 | corrected |
| REV 2 | -1.463 | -1.787 | 1950 | corrected |
| ESP amplifier | -2.557 | -2.712 | 725 | corrected |
| ESP band-pass | -2.176 | -2.176 | none | **the identity**: no step beat the analytical block |

## Frozen-holdout scorecard

Scored once, after the models were chosen, from 40 ms after the latency, in Rust (the corrected
output is `spice_neural_verify render`'s). Means over the holdout corners; the number of corners a
metric applies to is in brackets. Lower is better everywhere except ESR, where more negative is
better.

| Block | Model | MR-STFT (dB) | ESR (dB) | DC error (mV) | 1/3-octave (dB) | THD error (dB) | Self-oscillation pitch (cents) | Self-oscillation level (dB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| REV 1 | current analytical | **0.26** | -22.66 | 0.04 | **0.07** | **0.05** (3) | 0.08 (1) | **0.00** (1) |
| REV 1 | corrected | 0.52 | **-26.93** | 0.04 | 0.30 | 0.09 (3) | 0.08 (1) | 0.03 (1) |
| REV 2 | current analytical | 1.05 | -16.60 | 1.44 | **1.34** | 0.82 (3) | 2.05 (1) | **0.01** (1) |
| REV 2 | corrected | **1.03** | **-19.21** | **1.42** | 1.37 | **0.57** (3) | 2.05 (1) | 0.23 (1) |
| ESP amplifier | current analytical | 0.58 | -33.18 | **1.45** | 0.19 | **0.01** (3) | - | - |
| ESP amplifier | corrected | **0.50** | **-34.49** | 1.50 | **0.11** | 0.02 (3) | - | - |
| ESP band-pass | current analytical | 3.16 | -24.30 | 3.24 | 0.16 | 0.05 (3) | - | - |
| ESP band-pass | corrected (identity) | 3.16 | -24.30 | 3.24 | 0.16 | 0.05 (3) | - | - |

Per corner, in `artifacts/if20-spice-neural/scorecard.json` (not committed):

- **Where it helps.** Waveform error falls on every filter corner but one: REV 1's high-pass peak
  from -17.4 to -21.8 dB and dark-hot from -39.7 to -55.6 dB; REV 2's dual resonance on noise from
  -16.2 to -22.6 dB and its high-pass peak from -11.8 to -16.5 dB, where the THD error falls from
  0.81 to 0.08 dB. The ESP amplifier improves a little on four corners of five.
- **Where it does not.** REV 1's spectral errors grow (MR-STFT 0.26 to 0.52 dB, 1/3-octave 0.07 to
  0.30 dB): the corrector trades a small spectral tilt for a closer waveform, and REV 1 was already
  close. REV 1's screaming corner gets slightly worse (-26.9 to -26.5 dB ESR). REV 2's dark-hot
  corner keeps its 4.5 dB 1/3-octave error: that is the model's, not something a bounded residual
  can fix. The ESP band-pass is unchanged by construction.
- **Self-oscillation.** Pitch is unchanged (REV 1 0.08 cents, REV 2 2.05 cents from ngspice): the
  pitch is the model's loop's, and the corrector sits outside the loop. The level moves by 0.03 and
  0.23 dB. Self-oscillating waveforms are phase-free, so their ESR (-4 dB for REV 1) says nothing.
- **Not measured separately.** Intermodulation: the chord corners carry it, and their error is in
  the ESR, MR-STFT and 1/3-octave columns, but no IMD figure is computed.

## Real time

| Measure | Result | Where |
|---|---|---|
| Python to Rust | at most 4.4e-16 V over every holdout sample (REV 1 1.1e-16, REV 2 4.4e-16, ESP amplifier 2.2e-16, ESP band-pass 0) | `score.py` against `spice_neural_verify render` |
| Cost of one corrector | 0.30 % (REV 2) to 0.36 % (ESP amplifier) of one core at 48 kHz, 512-frame blocks, `--release` | `spice_neural_verify bench` |
| Cost beside the path | the HI REV 1 path is 9.1 % of one core and REV 2 4.8 %, so a corrector adds about 4 % and 6 % to its path | same |
| Allocation | none in `Corrector::process`, `set_knobs` or `NeuralPath::process` after construction (a counting global allocator, bytes and calls) | `correctors_allocate_nothing_and_are_silent_at_rest`, `corrected_paths_allocate_nothing_and_only_at_48_khz` |
| At rest | the correction is exactly 0 with no input (below 1e-12 V) | `correctors_allocate_nothing_and_are_silent_at_rest` |
| Bounds | NaN and infinite knobs, and NaN, infinite and huge inputs, give finite output whose correction stays within `B` = 1 V of the block's (limited) output | `correctors_are_bounded_under_abuse` |

The benchmarks ran on omarchy while other work ran beside them (load average about 17 on 16
threads), so the worst blocks it printed (up to 3.4 ms for a corrector alone) are preemption, not
the corrector; the means are the figure to read.

## What it does not do

- **It is not in the voice.** `NeuralPath` exists and is tested; nothing in the plug-in uses it.
  Whether a correction this small is worth carrying, and for which blocks, is the owner's call.
- **48 kHz only.** Trained at 48 kHz and the HI rate; at other host rates it stands aside.
- **The ESP runs at 48 kHz without oversampling** in this dataset, as the shipped `Esp` does at a
  48 kHz host; its clipping aliases, and ngspice's does not. The corrector does not remove aliasing.
- **0.2 s corners.** The clips are short; slow behaviour (envelopes, drift) is outside this test.

## Reproduction

```bash
export CARGO_TARGET_DIR=<your own target>
# Dataset (ngspice 47 through plugin-kit-spice; about 40 minutes on omarchy with 2 workers)
cargo run --release -p ms20 --example spice_neural_dataset -- $PWD/artifacts/if20-spice-neural/dataset --jobs 2
# Train (CPU is enough), export, build
python3 scripts/spice-neural/train.py --dataset artifacts/if20-spice-neural/dataset --out artifacts/if20-spice-neural/models --seeds 2
python3 scripts/spice-neural/export_rust.py --models artifacts/if20-spice-neural/models --out crates/ms20/src/hi/neural_weights.rs
# Render the holdout in Rust, benchmark, score once
cargo run --release -p ms20 --example spice_neural_verify -- render artifacts/if20-spice-neural/dataset artifacts/if20-spice-neural/rust_holdout --split holdout
cargo run --release -p ms20 --example spice_neural_verify -- bench --out-json artifacts/if20-spice-neural/bench.json
python3 scripts/spice-neural/score.py --dataset artifacts/if20-spice-neural/dataset --rust artifacts/if20-spice-neural/rust_holdout \
  --models artifacts/if20-spice-neural/models --bench artifacts/if20-spice-neural/bench.json --out artifacts/if20-spice-neural/scorecard.json
# Listening page (8 holdout corners: ngspice, current, corrected)
python3 scripts/spice-neural/listen_if20.py --dataset artifacts/if20-spice-neural/dataset --rust artifacts/if20-spice-neural/rust_holdout \
  --scorecard artifacts/if20-spice-neural/scorecard.json --out artifacts/if20-spice-neural-listen
```
