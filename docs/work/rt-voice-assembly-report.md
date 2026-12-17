# Real-Time Whole-Voice Assembly Report (REV 1, `REFERENCE_2026_11_23`)

Branch: `w/reference-2026-11-23-build` (local only; unpushed).

## Summary

All real-time (`hi`) sub-blocks are assembled into `ms20::hi::voice::Voice` on `Calibration::REFERENCE_2026_11_23` (REV 1 Korg35 filters + KLM-307 VCA), verified against full 13-section ngspice transient renders and benchmarked paced at 48 kHz (256 and 128 frames) under `~/.cache/daw-timing.lock`.

## Key Changes

1. **EG1 Q20 switching-charge model (`ee48934` + rail check):**
   - Modeled Q20's dynamic 4x4 BDF2 switching charges at key edges; `all-0-retrigger-in-attack` dropped from `1.409 mV` to `0.237 mV` aligned (ceiling tightened to `1.0 mV`; 12/12 `tests/eg1.rs` passing).
   - Recognized settled S-trigger levels at or above the high rail (`>= up - 1e-4`, where D24 is reverse-biased) and within `1 mV` of the low rail so `Eg1` stays on its fast `0.015 us` static path with the real hardware `Trigger` output (`~5.090 V` up / `-5.4 uV` down).

2. **Live modulation bus and allocation-free `set_panel` (`1cb755d` + parity fixes):**
   - `hi::total::Bus`: exact closed-form `IC6.b` (`@to_vcf`) and `IC4.b` (`@exp_control`) equations with source impedances (`mg::TRIANGLE_SOURCE`, `eg1.output_nodes().vco.r`) and allocation-free `set_panel`. `Bus::new` retains `Net::dc` parity for `vco_checksum`.
   - `hi::shapers::Shapers`: closed-form `PwDivider` (`set_pw`), `clear_watch` (zero overhead when RING is unselected), and `set_vco2_square` modeling `SW-4.reference`'s 0.1 ohm ground on VCO 2's comparator reference for `Square` and `Ring`.
   - `hi::eg2::Timing` / `hi::eg2::RateTiming` / `hi::eg2_events::Envelope`: allocation-free ADSR `set_panel` (rebuilding `Data` only when `eg2.hold` changes).
   - `hi::keyboard::Keys` & `hi::pitch::PitchPath`: `Table::shared` 4-range cache per VCO, closed-form VCO 2 `interval` divider and portamento tau, `Keys::midi_voltage` (exact `buffered[0..37]` on MIDI 36..=72, Hz/V extrapolated outside and clamped to `[0.25, 10.5]` V), and `PitchPath::tick_outputs_mod`.

3. **Assembled REV 1 voice (`hi::voice::Voice`):**
   - Wires `Trigger` -> `Eg1` + accepted D111 `eg2_events::Envelope` -> `Mg` -> `PitchPath` -> `Noise` / `Ring` / `Mixer` (with live `source_loads` and conditional RING watching) -> `rev1::Path` (`Rate::Hi`, `Read::SignalOut`).
   - Exposes `warm_shared_tables(&Calibration)` (~8-9 s cold in release) for off-audio-thread preparation.
   - `eg2_vcf` is wired as `-eg2_out.reverse` (exact `IC20.b` inversion of `sustain_wiper - eg2_vca`, verified against ngspice's `v(eg2_vcf)`).

## Bit-Identical Checksums

- `rev1_checksum` (`2026-11-06`): `1f0123f56fe052db` (unchanged)
- `vco_checksum` (`2026-11-06`): `6863bf0a03156a04` (unchanged)
- `vco_checksum` (`2026-11-23`): `4a019512263304ac` (unchanged)

## Whole-Voice ngspice Fidelity (`crates/ms20/tests/voice_hi.rs`, `REFERENCE_2026_11_23`)

All 4 cases run against full 13-section ngspice (`ms20_lab::voice::run_cached`, asserting clean DC `.op` with `filter_negative[0] < -12.0 V`) with 0 solver caps:

| Case | Metric | ngspice (96 kHz) | `hi::voice::Voice` (48 kHz) | Delta |
| --- | --- | --- | --- | --- |
| `basic_saw` | Pitch (sustain) | 523.611 Hz | 523.693 Hz | **+0.27 cents** |
| `basic_saw` | Sustain RMS | 0.04401 V | 0.04923 V | **+0.97 dB** |
| `basic_saw` | Release RMS | 0.02820 V | 0.03169 V | **+1.01 dB** |
| `basic_saw` | Harmonics 2..=20 worst rel diff | — | — | **1.55 dB** |
| `resonant_sweep` | Early attack / mid decay / late sustain RMS | 0.02265 / 0.04083 / 0.04046 V | 0.01830 / 0.04226 / 0.04601 V | **-1.85 / +0.30 / +1.12 dB** |
| `modulation_active` | Active RMS (EG1 pitch + MG LP mod) | 0.04482 V | 0.04618 V | **+0.26 dB** |
| `modulation_active` | Mean pitch (early/mid) | 523.81 / 522.84 Hz | 523.43 / 524.19 Hz | **+1.6 cents** |
| `noise_and_ring` | Active RMS (`Noise` + `Ring`, detuned) | 0.04982 V | 0.05156 V | **+0.30 dB** |

## Paced 48 kHz Cost (`scripts/realtime/bench_voice.sh`, `REFERENCE_2026_11_23`)

Measured on `Linux workstation` (Ryzen 7 7800X3D) at `nice 19` / `ionice -c3` under `~/.cache/daw-timing.lock` (3 x 2.10 s runs per case; host load average 30.6–51.9 during capture, 0 allocations per audio block, 0 solver caps):

### 256 frames (5.333 ms deadline)
| Case | Mean us/sample (3 runs) | Worst block CPU (ms) | Allocs | Caps |
| --- | --- | --- | --- | --- |
| `default` | 6.40 / 6.52 / 6.55 | 1.73 – 1.88 | 0 | 0 |
| `resonant_mod` | 6.30 / 6.38 / 6.09 | 1.44 – 2.06 | 0 | 0 |
| `heavy` (Noise+Ring+HP/LP PEAK 9/9.5+Porta) | 5.94 / 6.09 / 6.05 | 2.40 – 2.60 | 0 | 0 |
| `idle` | 5.08 / 5.96 / 6.26 | 1.68 – 1.89 | 0 | 0 |

### 128 frames (2.667 ms deadline)
| Case | Mean us/sample (3 runs) | Worst block CPU (ms) | Allocs | Caps |
| --- | --- | --- | --- | --- |
| `default` | 5.14 / 4.79 / 4.81 | 0.64 – 1.31 | 0 | 0 |
| `resonant_mod` | 4.74 / 4.64 / 4.64 | 1.30 – 1.31 | 0 | 0 |
| `heavy` | 5.47 / 5.63 / 5.54 | 1.27 – 1.38 | 0 | 0 |
| `idle` | 4.53 / 4.63 / 4.68 | 0.55 – 0.94 | 0 | 0 |

### Control-update latency (`set_panel`)
- Pitch / EG / MG / mixer updates: **1.95–2.40 us**, **0 allocations**.
- Filter / VCA knob turns (`Rev1::set_panel` linear reduction + operating point + pair table): **78–132 ms** — must be executed off the audio thread (or background worker swap) in a live DAW plug-in.
