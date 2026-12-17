# What recordings of original MS-20s show

These are measurements of the owner-approved D36 recordings, made on the Linux workstation on
2026-10-07. The reference has not been rendered, so this page supplies the recorded
side of deliverable 16 and the measurements to use on the eventual reference. It
makes no change to the circuit, its assumptions, its trims or its solver settings.
[The manifest](sources/recordings.tsv) supplies each download's URL, SHA-256,
size and licence. [The complete measurement data](recordings-data.json) retain
all twenty harmonic results, every window and every measured cycle or spectral
frame. There are 16 WAVs and 74 tone windows, including four snapshots of the
pulse sweep and one carrier snapshot of the modulation demonstration.

## Provenance and limits

| Source | Files measured | Provenance | Production and recording chain | Use |
|---|---|---|---|---|
| [Polynominal](http://www.polynominal.com/Korg-mini-ms-20/lpms20.wav) | `polynominal-lpms20.wav`, `polynominal-trims20.wav`, `polynominal-sawms20.wav`, `polynominal-widthms20.wav`, `polynominal-lfoms20.wav`. | Eric Pochesci's 1978 MS-20, described as fully working and calibrated in the manifest. | Filter production, controls, patch cables and chain are not stated. These clips fade and can be edited. Their directory's name does not establish an MS-20 mini: the manifest identifies the original unit. | Copyright Eric Pochesci, no licence stated. Private measurement only; the cached WAVs are read in place and never copied or committed. |
| [Alchemy Studio, archived ZIP](https://web.archive.org/web/2010id_/https://www.alchemystudio.it/FreeSamples/Korg-MS20%20oscillators.zip) | VCO1 triangle, saw, `pulsePW1` to `pulsePW5`, noise; VCO2 saw, `pulse1` and `pulse2`. The per-file tables below name each archive member. | Raw, unlooped MS-20 oscillator takes from 2003, recorded with a Creamware Pulsar, according to the ZIP's `readme.txt`. | Production, oscillator ranges, filter settings, exact pulse-width knob positions and clock accuracy are not stated. The readme calls the numbers 36 to 108 the sample centre notes and asks the listener to check tuning. | The files may be distributed unmodified with their readme, but no audio is committed or extracted here. |

Every source is checked against both its manifest hash and its byte count before
any WAV is decoded. ZIP members are decompressed in memory; their individual
hashes are retained as identifiers derived from the verified archive. All WAVs
are mono, 16-bit PCM at 44.1 kHz. No absolute level is measured or compared.

## Method and what each measure means

The functions in `crates/ms20-lab/src/measurements.rs` accept finite, uniformly
sampled signals at their actual rate, so the same functions accept the reference's
96 kHz output or an exported internal node. The FFT comes from the already-pinned
`plugin-kit-analysis`; no new source or package was downloaded.

Alchemy note detection uses 20 ms RMS blocks at 7 percent of that file's strongest
block, bridges internal gaps of at most 60 ms so a narrow 32 Hz pulse remains one
held note, excludes 150 ms at each edge, and measures the central 400 ms. This is
window selection, not a comparison of gains. Every detected note is measured:
most files contain seven, but `pulsePW5.wav` contains four, not seven. Polynominal
windows are stated explicitly below; the sweep snapshots are changing signals,
not assertions of steady settings.

| Measure | Method | It can tell | It cannot tell |
|---|---|---|---|
| Pitch and equal-temperament cents. | Normalized autocorrelation selects the shortest strong period in the declared band; eightfold interpolation of its spectrum avoids high-note integer-lag octave errors. A Hann-windowed fundamental peak, also interpolated eightfold, refines the frequency. Cents use A = 440 Hz and the nearest measured MIDI note; the data also retain cents against Alchemy's label. | Relative tuning and octave spacing in each recording; which peak is the fundamental. | The key played, the range selector, master tuning, calibration or sample-clock error. Zero padding interpolates a peak; it does not improve the window's physical resolution. |
| Harmonics 1 to 20. | Hann-weighted sinusoidal projections at multiples of the measured fundamental, in dB relative to harmonic 1. Harmonic 1 is 0 dB. Values at or above Nyquist are unavailable; numerical values are floored at -150 dB. | Recorded spectral shape at that pitch, independent of chain gain. | Harmonics removed by the chain, harmonics above 22.05 kHz, the recording's noise floor, or separate oscillator and filter contributions. Values below the practical noise floor are not physical bounds on distortion. |
| Saw linearity and reset. | Fold whole periods at the measured pitch, remove each cycle's gain and offset, fit the central 10 to 90 percent of the remaining ramp before the next reset, and measure 10 to 90 percent of the local reset jump. The local jump avoids mistaking a maximum moved by AC coupling for the start of the reset. | Output ramp curvature, ramp R-squared, normalized fit error and the recorded edge's duration. | The timing capacitor's discharge by itself. Source/output coupling, filters, anti-aliasing and 22.7 us sample spacing broaden or reshape the edge. Folding cannot restore missing bandwidth. |
| Triangle symmetry. | Rising time from the folded minimum to maximum as a fraction of the period; symmetry error is the distance from 0.5. | Symmetry of the recorded waveform. | Intrinsic triangle symmetry where coupling or filtering moves its extrema. |
| Pulse duty. | Fraction above the midpoint between each period's extrema, with interpolated threshold crossings. Positive duty and its complement are polarity dependent; minority duty is also retained. | Effective duty at the recorded output, including a sweep's first and last ten cycles and its extrema. | Electrical comparator duty at low pitches distorted by AC coupling; full knob travel from a partial sweep; a knob taper or labelled position that was not recorded. |
| Resonant peak and sharpness. | A 2048-sample Hann spectrogram, 46.44 ms windows and 23.22 ms hops, with 21.53 Hz bins. The overall strongest peak and a separate ridge are retained. The ridge starts in 1 to 20 kHz, then searches from 0.55 to 1.4 times the preceding peak, stopping at a boundary or below four bins. Sharpness is apparent peak frequency divided by its apparent half-power width. | A narrow high-frequency component and its downward sweep, separate from the stronger low-frequency tone. | Transfer-function Q: the input is unknown, a sweep broadens the line, and a Hann window limits narrow widths. Missing half-power crossings at DC or Nyquist are marked unavailable. A ridge can overlap an input harmonic. |
| Modulation rate and shape. | Audio-carrier cycle pitch follows the strongest rising slope near each predicted period, avoiding extra mean crossings caused by ringing. Pitch and positive duty are resampled to 200 Hz and linearly detrended; 2.56 s Hann windows track each proxy's strongest peak in 1 to 20 Hz. The audible carrier's saw shape is measured separately. | Rates visible indirectly in the demonstration and whether they stay constant. | The actual MG jack waveform or an exact MG knob setting. The pitch trace is not strongly periodic; the proxy spectra are broad, and chain effects or threshold movement can contribute. |
| Noise slope. | 16384-sample Hann Welch frames with half overlap; third-octave band powers and densities relative to the 1 kHz band. Fit power-density dB against log2 frequency from 125 Hz to 8 kHz. | Spectral coloration without comparing gains. White density is 0 dB per octave; pink density is about -3.01 dB per octave. | Noise-source voltage, the source alone rather than the chain, or the unit's pink output: this is the VCO1 noise selection. Integrated white band power rises by about 3.01 dB per octave because bands widen. |

Cycle residual is the RMS difference between the folded waveform and individually
normalized periods. It makes incoherent folding visible without claiming a
circuit tolerance. The tables give precision for reproducibility, not a claim of
that much physical accuracy.

## Findings and the comparisons to make

| Finding from the recordings | Circuit implication and limit | Reference notes to compare |
|---|---|---|
| Alchemy's VCO1 tones sound approximately one octave below the readme's centre-note labels: 32.6 to 2068 Hz. VCO2 follows the labels: 65.5 to 4188 Hz. | Keep both the label and the measured note. This is not evidence of a keyboard error: range settings and sample mappings are unknown. Compare octave ratios after removing each series' tuning offset. | `normal`, `keyboard-key-0`, `keyboard-key-12`, `keyboard-key-36`, `rangeone-1`, `rangeone-4`, `rangeone-8`, `rangetwo-1`, `rangetwo-2`, `rangetwo-8`. Add isolated oscillator series at the measured MIDI notes; the existing four C keys do not cover seven octaves through range settings by themselves. |
| VCO1's saw cents against the sounding C go from -5.64 at MIDI 24 to -21.03 at MIDI 96; its six octave intervals are about 1194.70, 1198.90, 1200.72, 1198.12, 1198.78 and 1193.39 cents. VCO2's saw goes from +3.16 at MIDI 36 to +0.28 at MIDI 108, with intervals about 1197.13, 1200.24, 1201.32, 1200.31, 1199.26 and 1198.86 cents. | The units' combined keyboard and VCO scaling can be compared to the drawn octave halving and oscillator scale. This does not isolate which circuit caused an error, and it does not justify fitting the reference to A = 440 Hz. | The same key and range series, with master tuning recorded and VCOs exported separately. |
| Alchemy's saw resets are about 32 to 54 us at the recorded output. Polynominal's saw reset is about 290 us; its ramp R-squared is about 0.572. At middle and high pitches Alchemy's ramp R-squared is about 0.995 to 1.000, while low-note ramps curve strongly. | This is consistent with substantial chain/output filtering, but its division between the synth and the recorder is unknown. It cannot distinguish A15's added 10 ohm capacitor resistance or D38's 1.3 us internal discharge from a faster reset: both are far below the 44.1 kHz sampling interval and audio bandwidth. Do not fit either on these files. | `normal` with each oscillator isolated, `waveformone-triangle`, and a note to add: isolated VCO saws at the same pitches, saving both the timing ramp and the recorded output. Apply an explicitly documented recording-band filter before comparing output edge widths. |
| Polynominal's triangle rises through 43.16 percent of its period. Alchemy's triangle is near 50 percent from roughly 260 Hz upward, while its 65 Hz tone gives 64.36 percent. | Compare symmetry by pitch. Low-note extrema and even harmonics can move with AC coupling, so a single low triangle cannot settle the shaping circuit. | `waveformone-triangle`; add isolated VCO1 triangles across the same note and range series. |
| In Alchemy's less distorted middle notes, VCO1's five pulse takes give minority duties near 50, 43.6, 28.1, 14.9 and 1.7 to 2.0 percent. Only four pitches exist in the narrowest take. VCO2's square is near 50 percent and its narrow pulse is near 6 percent until the recording bandwidth broadens the highest notes. | These cover a broad PW range but do not name control fractions or establish the exact minimum. Low-note duty anomalies, such as a nominal square giving 56.6 percent, demonstrate why recorded midpoint duty is not automatically comparator duty. | `waveformone-pulse`, `pulsewidth-middle`, `pulsewidth-maximum`, `waveformtwo-square`, `waveformtwo-pulse`. Add isolated pulses at matched pitches; the PW control rows leave WaveformOne at the default saw, so they need pulse-selector variants to compare this measure. |
| Polynominal's positive-duty sweep covers about 41.26 to 83.11 percent, starts at 42.75 percent and ends at 81.06 percent by ten-cycle means. Complete measured cycles span 0.0365 to 1.9886 s; onset shaping affects the earliest cycles. | This is a recorded trajectory, not proof that VCO1's PW control spans only that interval or ends at those settings. Its first, last and extreme duties can be compared without assuming a taper. | Add an isolated VCO1 pulse sweep with its actual control trajectory recorded. The existing PW endpoints remain useful once the pulse selector is set. |
| The low-pass clip has a narrow component around 19.1 to 19.2 kHz before 0.5 s, then a ridge around 16.96 kHz at 0.58 s, 6.26 kHz at 0.77 s, 1.32 kHz at 1.04 s and 117 Hz at 1.60 s. A stronger tone around 127 Hz persists through much of the clip. | The narrow sweeping line is compatible with self-oscillation, but the recording cannot establish it: input, peak control and patch are not documented. No confirmed self-oscillation frequency can be assigned. If the line is free-running, its observed frequency is the candidate ridge tabulated below; proximity to Nyquist also leaves aliasing uncertainty at its high end. Apparent width is a spectral observation, not transfer Q. | `lppeak-middle`, `lppeak-maximum`, `lpcutoff-minimum`, `lpcutoff-middle`, `normal`. Add a low-pass cutoff sweep at known peak, plus an input-muted low-pass note at maximum peak, saving the filter output. That note is needed to establish self-oscillation independently of input harmonics. |
| The modulation demonstration retains a saw carrier near 64.7 Hz. Duty-proxy peaks are about 3.48, 7.29 and 6.77 Hz at window centres 1.50, 2.78 and 4.06 s; pitch-proxy peaks disagree at about 11.53, 7.28 and 11.02 Hz. | There is no single confirmed MG rate or MG waveform shape here. Broad and differing proxy peaks can reflect changing modulation, threshold/coupling effects or noise; the carrier's measured saw shape is not the MG's electrical shape. Keep both traces for a matched audio comparison rather than select one as a calibration target. | `pitchmg-middle`, `pitchmg-maximum`, `mgrate-minimum`, `mgrate-maximum`, `mgshape-minimum`, `mgshape-maximum`, `normal`. Add direct `mg_triangle` and `mg_pulse` exports at documented settings, and an audio demonstration with those settings and routing recorded. |
| Alchemy's VCO1 noise density slope is about -0.79 dB per octave over 125 Hz to 8 kHz. | It is neither an ideal flat spectrum nor a direct measurement of the source transistor alone. Compare relative band densities with the same filter path and window; no noise gain is inferred. | `waveformone-noise`. `pink-audio` is a separate pink-output patch and is not the matching recording. Add a white-output export if source-versus-output coloration needs to be separated. |

The named notes above are from [the reference plan](reference-plan.md). Added
notes are proposals for the lead; this task does not edit that plan. First compare
pitch ratios, gain-independent harmonics and shape at matched pitches. Then
compare the cutoff and modulation trajectories only where the patch and control
history can be matched. Envelope timings are not claimed from these edited fades.

## Reproducing and checking the measurements

At nice 19, with an otherwise private build directory:

```sh
ionice -c3 env CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=/path/to/recordings-target cargo build --offline -p ms20-lab --bin measure-recording
ionice -c3 python3 -B scripts/measure-recordings.py --binary /path/to/recordings-target/debug/measure-recording
ionice -c3 env CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=/path/to/recordings-target REQUIRE_NGSPICE=1 MS20_REQUIRE_RECORDINGS=1 cargo test --offline --workspace
```

The driver regenerates the JSON and the marked tables below; `--check` regenerates
in memory and requires both to match. `recording_sources_regenerate_committed_data_and_tables`
runs this check when all cached downloads are present, and fails on missing sources
when `MS20_REQUIRE_RECORDINGS=1`. It requires the same originating machine.
`recording_driver_checks_hashes_short_wavs_note_gaps_and_missing_tools` runs the
Python driver tests from cargo. The synthetic Rust tests named
`fundamental_selection_rejects_the_octave_trap_and_shape_measures_asymmetry`,
`high_note_fractional_period_does_not_select_two_cycles`,
`recording_pitch_harmonics_and_shapes_recover_synthetic_waves_independent_of_gain`,
`reset_uses_its_local_jump_when_ac_coupling_moves_the_wave_maximum`,
`finite_reset_ramp_linearity_excludes_the_next_reset`,
`cycle_track_follows_a_known_pulse_width_sweep`,
`pulse_edge_tracking_keeps_one_cycle_through_ac_coupling_and_fade`,
`spectrogram_recovers_a_chirp_and_flags_the_window_width`,
`resonance_ridge_tracks_a_sweep_below_a_stronger_input_tone`,
`banded_spectrogram_recovers_modulation_beneath_an_audio_component`,
`noise_density_slope_distinguishes_white_and_pink_synthetic_spectra`,
`harmonics_mark_above_nyquist_and_do_not_hide_short_or_nan_input` and
`all_recording_measures_reject_nan_short_silent_and_invalid_rate` enforce the
measurements' stated behavior and invalid-input guards.

## Per-file results

All harmonic values below are relative to the fundamental in dB. “Unavailable”
means that harmonic is at or above 22.05 kHz. The data retain all frames; spectral
tables print every fourth frame and the last, while the modulation proxy tables
print all three windows. A “yes” in the window-limited column prevents interpreting
its frequency/width ratio as a resolved sharpness measurement.

<!-- generated recording measurements -->

| File or archive member | Duration (s) | What is measured |
|---|---|---|
| `polynominal-lpms20.wav` | 2.306 | Resonance ridge and overall spectral peak. |
| `polynominal-trims20.wav` | 0.650 | 1 tone windows: pitch, twenty harmonics and shape. |
| `polynominal-sawms20.wav` | 0.592 | 1 tone windows: pitch, twenty harmonics and shape. |
| `polynominal-widthms20.wav` | 2.012 | 4 tone windows: pitch, twenty harmonics and shape. |
| `polynominal-lfoms20.wav` | 5.885 | 1 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator2 complete/Sawtooth.wav` | 11.703 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator2 complete/pulse1.wav` | 13.584 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator2 complete/pulse2.wav` | 13.026 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/triangle.wav` | 13.862 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/pulsePW1.wav` | 12.129 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/sawtooth.wav` | 13.142 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/pulsePW2.wav` | 12.423 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/pulsePW3.wav` | 12.768 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/pulsePW4.wav` | 12.768 | 7 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/pulsePW5.wav` | 7.094 | 4 tone windows: pitch, twenty harmonics and shape. |
| `Oscillator1 complete/noise.wav` | 3.120 | Noise spectrum and slope. |

### `polynominal-lpms20.wav`

The resonance candidate ridge is below. The overall strongest peak and every ridge frame are retained in the JSON.

| Centre (s) | Peak (Hz) | Apparent width (Hz) | Frequency / width | Window limited | Five-bin power fraction |
|---|---|---|---|---|---|
| 0.023 | 19193.24 | 42.18 | 455.05 | yes | 0.266 |
| 0.116 | 19130.59 | 44.83 | 426.77 | no | 0.266 |
| 0.209 | 19060.22 | 30.96 | 615.63 | yes | 0.247 |
| 0.302 | 19122.68 | 29.75 | 642.69 | yes | 0.239 |
| 0.395 | 19199.51 | 40.15 | 478.19 | yes | 0.202 |
| 0.488 | 19109.23 | 43.33 | 440.97 | no | 0.208 |
| 0.580 | 16957.33 | 114.99 | 147.47 | no | 0.067 |
| 0.673 | 11092.60 | 150.92 | 73.50 | no | 0.137 |
| 0.766 | 6258.91 | 157.90 | 39.64 | no | 0.170 |
| 0.859 | 3674.99 | 97.26 | 37.79 | no | 0.202 |
| 0.952 | 2150.95 | 114.46 | 18.79 | no | 0.252 |
| 1.045 | 1323.37 | 118.02 | 11.21 | no | 0.385 |
| 1.138 | 819.19 | 130.87 | 6.26 | no | 0.310 |
| 1.231 | 526.01 | 43.79 | 12.01 | no | 0.479 |
| 1.324 | 373.70 | 41.90 | 8.92 | yes | 0.571 |
| 1.416 | 234.79 | 33.59 | 6.99 | yes | 0.564 |
| 1.509 | 126.90 | 27.81 | 4.56 | yes | 0.833 |
| 1.602 | 117.37 | 44.47 | 2.64 | no | 0.977 |
| 1.625 | 129.08 | 28.20 | 4.58 | yes | 0.559 |

Ridge stop: peak reached the search boundary; ridge identity is no longer established.

The overall peak through the complete clip is below; it often follows the input tone rather than the ridge.

| Centre (s) | Peak (Hz) | Apparent width (Hz) | Frequency / width | Window limited | Five-bin power fraction |
|---|---|---|---|---|---|
| 0.023 | 127.82 | 29.71 | 4.30 | yes | 0.277 |
| 0.116 | 127.27 | 29.19 | 4.36 | yes | 0.266 |
| 0.209 | 127.30 | 29.15 | 4.37 | yes | 0.268 |
| 0.302 | 127.35 | 29.12 | 4.37 | yes | 0.289 |
| 0.395 | 127.51 | 29.06 | 4.39 | yes | 0.320 |
| 0.488 | 127.56 | 29.04 | 4.39 | yes | 0.335 |
| 0.580 | 127.55 | 29.03 | 4.39 | yes | 0.315 |
| 0.673 | 127.43 | 29.11 | 4.38 | yes | 0.276 |
| 0.766 | 127.35 | 29.12 | 4.37 | yes | 0.241 |
| 0.859 | 127.25 | 29.15 | 4.37 | yes | 0.228 |
| 0.952 | 127.24 | 29.21 | 4.36 | yes | 0.226 |
| 1.045 | 127.97 | 29.12 | 4.39 | yes | 0.249 |
| 1.138 | 127.42 | 29.62 | 4.30 | yes | 0.252 |
| 1.231 | 526.01 | 43.79 | 12.01 | no | 0.479 |
| 1.324 | 373.70 | 41.90 | 8.92 | yes | 0.571 |
| 1.416 | 234.79 | 33.59 | 6.99 | yes | 0.564 |
| 1.509 | 126.90 | 27.81 | 4.56 | yes | 0.833 |
| 1.602 | 117.37 | 44.47 | 2.64 | no | 0.977 |
| 1.695 | 65.75 | 31.87 | 2.06 | yes | 0.976 |
| 1.788 | 42.41 | 26.87 | 1.58 | yes | 0.997 |
| 1.881 | 21.91 | 36.02 | 0.61 | yes | 0.996 |
| 1.974 | 21.11 | 38.13 | 0.55 | yes | 0.998 |
| 2.067 | 19.24 | Unavailable | Unavailable | Unavailable | 0.998 |
| 2.159 | 16.07 | Unavailable | Unavailable | Unavailable | 0.999 |
| 2.252 | 18.27 | Unavailable | Unavailable | Unavailable | 0.999 |
| 2.276 | 23.21 | 30.17 | 0.77 | yes | 0.998 |

### `polynominal-trims20.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | Unstated | 36 | 0.0500 to 0.3500 | 65.1364 | -7.16 | Rise 43.16%; symmetry error 6.84 percentage points. | 0.0097 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -20.1 | -21.8 | -30.8 | -33.8 | -37.0 | -40.5 | -41.5 | -44.3 | -45.3 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -47.0 | -48.3 | -49.2 | -50.6 | -51.1 | -52.4 | -52.8 | -53.8 | -54.4 | -55.1 |

### `polynominal-sawms20.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | Unstated | 36 | 0.0500 to 0.3500 | 65.1256 | -7.45 | Ramp R-squared 0.5716; fit error 0.1313; reset 294.6 us. | 0.0452 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -5.7 | -9.8 | -13.0 | -15.5 | -17.5 | -19.2 | -20.6 | -21.8 | -22.9 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -23.9 | -24.9 | -25.7 | -26.5 | -27.2 | -27.9 | -28.6 | -29.2 | -29.8 | -30.4 |

### `polynominal-widthms20.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | Unstated | 36 | 0.1000 to 0.2600 | 64.8320 | -15.27 | Positive duty 41.71%; minority 41.71%. | 0.0158 |
| 2 | Unstated | 36 | 0.5000 to 0.6600 | 64.9872 | -11.13 | Positive duty 42.34%; minority 42.34%. | 0.0278 |
| 3 | Unstated | 36 | 1.0000 to 1.1600 | 64.9121 | -13.13 | Positive duty 52.48%; minority 47.52%. | 0.0229 |
| 4 | Unstated | 36 | 1.6500 to 1.8100 | 64.9980 | -10.84 | Positive duty 75.67%; minority 24.33%. | 0.0348 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -24.3 | -10.2 | -29.7 | -16.0 | -32.9 | -19.7 | -34.7 | -22.3 | -35.8 |
| 2 | 0.0 | -18.4 | -10.9 | -21.8 | -17.3 | -23.6 | -22.0 | -24.7 | -26.1 | -25.7 |
| 3 | 0.0 | -7.8 | -20.2 | -13.2 | -21.8 | -22.1 | -19.7 | -35.4 | -23.7 | -24.7 |
| 4 | 0.0 | -3.2 | -10.0 | -29.6 | -17.9 | -15.7 | -19.0 | -32.2 | -25.6 | -21.4 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -24.4 | -36.5 | -26.1 | -37.0 | -27.6 | -37.4 | -28.9 | -37.7 | -30.1 | -38.0 |
| 2 | -30.2 | -26.6 | -34.9 | -27.5 | -41.6 | -28.6 | -53.7 | -29.8 | -45.6 | -31.2 |
| 3 | -39.3 | -25.3 | -30.0 | -32.9 | -27.3 | -37.7 | -31.1 | -29.9 | -59.9 | -30.9 |
| 4 | -23.2 | -33.2 | -31.1 | -25.2 | -26.0 | -33.9 | -36.1 | -28.3 | -28.2 | -34.5 |

| Measure | Positive duty (%) |
|---|---|
| Minimum | 41.26 |
| Maximum | 83.11 |
| First ten cycles | 42.75 |
| Last ten cycles | 81.06 |

The measured cycle centres span 0.0365 to 1.9886 s. Every cycle is in the JSON.

### `polynominal-lfoms20.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | Unstated | 36 | 0.0500 to 0.3500 | 64.6716 | -19.56 | Ramp R-squared 0.5531; fit error 0.1381; reset 189.4 us. | 0.0343 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -5.7 | -9.8 | -12.9 | -15.4 | -17.4 | -19.1 | -20.5 | -21.7 | -22.8 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -23.7 | -24.6 | -25.4 | -26.1 | -26.8 | -27.4 | -28.0 | -28.6 | -29.2 | -29.7 |

The carrier pitch proxy's spectral peaks are below.

| Centre (s) | Peak (Hz) | Apparent width (Hz) | Frequency / width | Window limited | Five-bin power fraction |
|---|---|---|---|---|---|
| 1.504 | 11.53 | 0.78 | 14.73 | no | 0.088 |
| 2.784 | 7.28 | 1.11 | 6.56 | no | 0.156 |
| 4.064 | 11.02 | 2.67 | 4.13 | no | 0.212 |

The positive duty proxy's spectral peaks are below.

| Centre (s) | Peak (Hz) | Apparent width (Hz) | Frequency / width | Window limited | Five-bin power fraction |
|---|---|---|---|---|---|
| 1.504 | 3.48 | 1.36 | 2.55 | no | 0.163 |
| 2.784 | 7.29 | 0.91 | 7.98 | no | 0.137 |
| 4.064 | 6.77 | 0.81 | 8.31 | no | 0.138 |

Carrier pitch range: 63.5465 to 66.0825 Hz. The direct MG waveform and its symmetry are unavailable from this audio demonstration.

### `Oscillator2 complete/Sawtooth.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 36 | 0.5800 to 0.9800 | 65.5260 | 3.16 | Ramp R-squared 0.6518; fit error 0.1377; reset 50.0 us. | 0.0060 |
| 2 | 48 | 48 | 2.1900 to 2.5900 | 130.8352 | 0.30 | Ramp R-squared 0.9601; fit error 0.0616; reset 44.3 us. | 0.0052 |
| 3 | 60 | 60 | 3.8500 to 4.2500 | 261.7066 | 0.54 | Ramp R-squared 0.9970; fit error 0.0155; reset 42.6 us. | 0.0062 |
| 4 | 72 | 72 | 5.5500 to 5.9500 | 523.8117 | 1.85 | Ramp R-squared 0.9956; fit error 0.0167; reset 40.0 us. | 0.0082 |
| 5 | 84 | 84 | 7.2400 to 7.6400 | 1047.8111 | 2.16 | Ramp R-squared 0.9983; fit error 0.0101; reset 37.7 us. | 0.0102 |
| 6 | 96 | 96 | 8.9800 to 9.3800 | 2094.7324 | 1.43 | Ramp R-squared 0.9995; fit error 0.0055; reset 35.4 us. | 0.0163 |
| 7 | 108 | 108 | 10.6900 to 11.0900 | 4186.6977 | 0.28 | Ramp R-squared 0.9996; fit error 0.0052; reset 31.9 us. | 0.0260 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -5.8 | -10.0 | -13.1 | -15.6 | -17.5 | -19.1 | -20.5 | -21.7 | -22.7 |
| 2 | 0.0 | -7.4 | -11.8 | -14.8 | -17.0 | -18.7 | -20.2 | -21.4 | -22.5 | -23.5 |
| 3 | 0.0 | -7.4 | -11.4 | -14.1 | -16.1 | -17.8 | -19.2 | -20.4 | -21.5 | -22.4 |
| 4 | 0.0 | -6.7 | -10.4 | -13.0 | -15.0 | -16.7 | -18.2 | -19.5 | -20.7 | -21.8 |
| 5 | 0.0 | -6.4 | -10.1 | -12.9 | -15.1 | -17.1 | -18.8 | -20.5 | -22.0 | -23.5 |
| 6 | 0.0 | -6.6 | -10.8 | -14.1 | -17.1 | -19.9 | -22.4 | -24.9 | -27.2 | -30.1 |
| 7 | 0.0 | -7.6 | -13.4 | -18.3 | -23.5 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -23.6 | -24.5 | -25.2 | -25.9 | -26.6 | -27.1 | -27.7 | -28.2 | -28.7 | -29.2 |
| 2 | -24.3 | -25.1 | -25.9 | -26.5 | -27.2 | -27.7 | -28.3 | -28.8 | -29.3 | -29.8 |
| 3 | -23.3 | -24.1 | -24.9 | -25.6 | -26.2 | -26.9 | -27.5 | -28.0 | -28.6 | -29.1 |
| 4 | -22.8 | -23.7 | -24.6 | -25.5 | -26.3 | -27.1 | -27.8 | -28.6 | -29.3 | -30.0 |
| 5 | -24.9 | -26.2 | -27.5 | -28.7 | -29.9 | -31.1 | -32.3 | -33.4 | -34.5 | -36.3 |
| 6 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator2 complete/pulse1.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 36 | 0.5900 to 0.9900 | 65.5736 | 4.42 | Positive duty 56.65%; minority 43.35%. | 0.0018 |
| 2 | 48 | 48 | 2.4600 to 2.8600 | 130.9073 | 1.25 | Positive duty 49.80%; minority 49.80%. | 0.0020 |
| 3 | 60 | 60 | 4.2800 to 4.6800 | 261.8329 | 1.37 | Positive duty 50.00%; minority 50.00%. | 0.0028 |
| 4 | 72 | 72 | 6.1400 to 6.5400 | 524.0403 | 2.61 | Positive duty 50.08%; minority 49.92%. | 0.0057 |
| 5 | 84 | 84 | 8.2100 to 8.6100 | 1048.2402 | 2.87 | Positive duty 50.02%; minority 49.98%. | 0.0095 |
| 6 | 96 | 96 | 10.1800 to 10.5800 | 2095.5345 | 2.09 | Positive duty 49.75%; minority 49.75%. | 0.0137 |
| 7 | 108 | 108 | 12.4000 to 12.8000 | 4188.2445 | 0.92 | Positive duty 49.20%; minority 49.20%. | 0.0189 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -25.6 | -10.4 | -31.0 | -16.1 | -34.1 | -19.8 | -35.9 | -22.4 | -36.9 |
| 2 | 0.0 | -31.0 | -12.1 | -37.7 | -17.3 | -41.1 | -20.5 | -43.1 | -22.9 | -44.5 |
| 3 | 0.0 | -36.6 | -11.5 | -43.3 | -16.2 | -47.3 | -19.3 | -50.5 | -21.6 | -53.4 |
| 4 | 0.0 | -41.4 | -10.4 | -47.2 | -15.1 | -50.2 | -18.3 | -51.8 | -20.8 | -52.7 |
| 5 | 0.0 | -47.7 | -10.1 | -56.0 | -15.1 | -57.7 | -18.9 | -55.8 | -22.2 | -54.6 |
| 6 | 0.0 | -44.9 | -10.8 | -44.0 | -17.4 | -44.0 | -23.1 | -45.2 | -28.5 | -48.0 |
| 7 | 0.0 | -32.9 | -13.7 | -35.6 | -25.3 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -24.4 | -37.6 | -26.0 | -38.0 | -27.5 | -38.3 | -28.7 | -38.6 | -29.8 | -38.8 |
| 2 | -24.7 | -45.5 | -26.2 | -46.1 | -27.6 | -46.7 | -28.7 | -47.1 | -29.8 | -47.4 |
| 3 | -23.5 | -56.1 | -25.1 | -59.1 | -26.5 | -62.4 | -27.8 | -66.7 | -28.9 | -72.9 |
| 4 | -22.9 | -53.2 | -24.8 | -53.6 | -26.6 | -53.7 | -28.3 | -53.9 | -29.9 | -54.1 |
| 5 | -25.2 | -54.2 | -28.1 | -54.5 | -30.9 | -55.1 | -33.6 | -56.1 | -36.4 | -58.1 |
| 6 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator2 complete/pulse2.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 36 | 0.6800 to 1.0800 | 65.5588 | 4.03 | Positive duty 6.57%; minority 6.57%. | 0.0033 |
| 2 | 48 | 48 | 2.3600 to 2.7600 | 130.8854 | 0.96 | Positive duty 6.27%; minority 6.27%. | 0.0029 |
| 3 | 60 | 60 | 4.2100 to 4.6100 | 261.7943 | 1.12 | Positive duty 6.07%; minority 6.07%. | 0.0038 |
| 4 | 72 | 72 | 5.9500 to 6.3500 | 523.9736 | 2.39 | Positive duty 5.95%; minority 5.95%. | 0.0084 |
| 5 | 84 | 84 | 7.9200 to 8.3200 | 1048.1194 | 2.67 | Positive duty 6.09%; minority 6.09%. | 0.0135 |
| 6 | 96 | 96 | 9.9600 to 10.3600 | 2095.2663 | 1.87 | Positive duty 8.80%; minority 8.80%. | 0.0294 |
| 7 | 108 | 108 | 11.9300 to 12.3300 | 4187.7154 | 0.71 | Positive duty 16.01%; minority 16.01%. | 0.0572 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -0.0 | -1.1 | -2.2 | -3.3 | -4.5 | -5.6 | -6.9 | -8.4 | -10.1 |
| 2 | 0.0 | -1.7 | -2.9 | -3.8 | -4.6 | -5.4 | -6.3 | -7.4 | -8.6 | -10.0 |
| 3 | 0.0 | -1.6 | -2.3 | -2.9 | -3.5 | -4.2 | -5.0 | -6.0 | -7.1 | -8.5 |
| 4 | 0.0 | -0.8 | -1.3 | -1.7 | -2.3 | -3.0 | -3.9 | -4.9 | -6.1 | -7.5 |
| 5 | 0.0 | -0.4 | -0.9 | -1.5 | -2.3 | -3.3 | -4.4 | -5.7 | -7.2 | -8.9 |
| 6 | 0.0 | -0.6 | -1.6 | -2.8 | -4.4 | -6.2 | -8.2 | -10.4 | -12.7 | -16.0 |
| 7 | 0.0 | -1.6 | -3.9 | -6.6 | -10.2 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -12.1 | -14.6 | -17.9 | -22.8 | -32.3 | -32.9 | -24.6 | -21.0 | -18.9 | -17.7 |
| 2 | -11.8 | -13.9 | -16.5 | -20.2 | -25.8 | -41.1 | -30.6 | -24.2 | -21.1 | -19.3 |
| 3 | -10.1 | -12.0 | -14.4 | -17.6 | -22.1 | -30.7 | -36.8 | -25.7 | -21.6 | -19.4 |
| 4 | -9.1 | -11.1 | -13.5 | -16.5 | -20.6 | -27.2 | -42.3 | -28.7 | -23.8 | -21.3 |
| 5 | -10.9 | -13.2 | -15.8 | -18.8 | -22.6 | -27.6 | -34.9 | -38.7 | -33.2 | -31.0 |
| 6 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator1 complete/triangle.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 24 | 0.8200 to 1.2200 | 32.5860 | -6.21 | Rise 51.66%; symmetry error 1.66 percentage points. | 0.0013 |
| 2 | 48 | 36 | 2.8100 to 3.2100 | 64.9906 | -11.04 | Rise 64.36%; symmetry error 14.36 percentage points. | 0.0016 |
| 3 | 60 | 48 | 4.8300 to 5.2300 | 129.9026 | -12.09 | Rise 54.10%; symmetry error 4.10 percentage points. | 0.0012 |
| 4 | 72 | 60 | 6.7800 to 7.1800 | 259.9184 | -11.33 | Rise 50.00%; symmetry error 0.00 percentage points. | 0.0014 |
| 5 | 84 | 72 | 8.7300 to 9.1300 | 519.2844 | -13.17 | Rise 49.61%; symmetry error 0.39 percentage points. | 0.0019 |
| 6 | 96 | 84 | 10.6300 to 11.0300 | 1037.8439 | -14.38 | Rise 49.32%; symmetry error 0.68 percentage points. | 0.0029 |
| 7 | 108 | 96 | 12.7600 to 13.1600 | 2067.7932 | -20.98 | Rise 49.71%; symmetry error 0.29 percentage points. | 0.0056 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -17.6 | -16.6 | -24.0 | -26.6 | -29.8 | -32.3 | -34.3 | -35.7 | -37.7 |
| 2 | 0.0 | -20.4 | -21.6 | -31.0 | -33.4 | -37.1 | -40.2 | -41.6 | -44.1 | -45.1 |
| 3 | 0.0 | -24.4 | -23.9 | -34.3 | -35.5 | -39.5 | -42.6 | -43.5 | -46.8 | -46.9 |
| 4 | 0.0 | -26.6 | -23.4 | -34.2 | -34.5 | -38.7 | -41.3 | -42.4 | -45.5 | -45.7 |
| 5 | 0.0 | -26.9 | -22.2 | -33.2 | -32.8 | -37.3 | -39.3 | -40.9 | -43.1 | -44.2 |
| 6 | 0.0 | -26.7 | -21.6 | -32.6 | -31.9 | -36.9 | -38.2 | -40.9 | -42.2 | -44.6 |
| 7 | 0.0 | -26.5 | -21.8 | -33.0 | -32.9 | -38.8 | -40.4 | -44.7 | -46.0 | -51.0 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -38.3 | -40.3 | -40.4 | -42.1 | -42.2 | -43.6 | -43.8 | -44.7 | -45.2 | -45.7 |
| 2 | -46.8 | -47.9 | -48.8 | -50.1 | -50.5 | -51.8 | -52.0 | -53.1 | -53.3 | -54.1 |
| 3 | -49.5 | -49.9 | -51.4 | -52.4 | -52.9 | -54.5 | -54.2 | -56.1 | -55.3 | -57.5 |
| 4 | -48.0 | -48.6 | -49.7 | -51.3 | -50.9 | -53.5 | -51.9 | -55.4 | -52.8 | -56.8 |
| 5 | -45.4 | -47.2 | -47.0 | -49.7 | -48.3 | -52.0 | -49.5 | -53.8 | -50.6 | -55.4 |
| 6 | -44.9 | -48.1 | -47.2 | -51.2 | -49.3 | -54.1 | -51.4 | -56.6 | -53.5 | -59.3 |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator1 complete/pulsePW1.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 24 | 0.7100 to 1.1100 | 32.5844 | -6.30 | Positive duty 52.32%; minority 47.68%. | 0.0035 |
| 2 | 48 | 36 | 2.4800 to 2.8800 | 64.9877 | -11.12 | Positive duty 56.56%; minority 43.44%. | 0.0042 |
| 3 | 60 | 48 | 4.2300 to 4.6300 | 129.8998 | -12.12 | Positive duty 49.77%; minority 49.77%. | 0.0029 |
| 4 | 72 | 60 | 5.8800 to 6.2800 | 259.9146 | -11.36 | Positive duty 49.99%; minority 49.99%. | 0.0031 |
| 5 | 84 | 72 | 7.5900 to 7.9900 | 519.2730 | -13.21 | Positive duty 50.08%; minority 49.92%. | 0.0060 |
| 6 | 96 | 84 | 9.3800 to 9.7800 | 1037.8275 | -14.41 | Positive duty 50.05%; minority 49.95%. | 0.0094 |
| 7 | 108 | 96 | 11.1700 to 11.5700 | 2067.7296 | -21.03 | Positive duty 49.83%; minority 49.83%. | 0.0135 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -20.2 | -6.3 | -21.8 | -11.6 | -23.8 | -15.5 | -25.3 | -18.6 | -26.4 |
| 2 | 0.0 | -25.3 | -10.3 | -30.6 | -16.1 | -33.6 | -19.7 | -35.3 | -22.4 | -36.2 |
| 3 | 0.0 | -30.9 | -12.0 | -37.5 | -17.3 | -40.8 | -20.5 | -42.7 | -22.9 | -43.9 |
| 4 | 0.0 | -36.6 | -11.5 | -43.3 | -16.2 | -47.4 | -19.3 | -50.6 | -21.6 | -53.5 |
| 5 | 0.0 | -41.5 | -10.4 | -47.2 | -15.1 | -50.1 | -18.3 | -51.7 | -20.8 | -52.5 |
| 6 | 0.0 | -47.2 | -10.1 | -53.3 | -15.2 | -54.5 | -19.0 | -53.8 | -22.3 | -53.4 |
| 7 | 0.0 | -48.4 | -10.8 | -46.1 | -17.4 | -45.4 | -23.1 | -46.4 | -28.6 | -48.7 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -21.1 | -27.1 | -23.3 | -27.7 | -25.2 | -28.2 | -27.1 | -28.6 | -28.8 | -28.9 |
| 2 | -24.4 | -36.8 | -26.1 | -37.3 | -27.5 | -37.6 | -28.8 | -37.8 | -29.9 | -38.0 |
| 3 | -24.7 | -44.8 | -26.3 | -45.4 | -27.6 | -45.9 | -28.8 | -46.2 | -29.8 | -46.5 |
| 4 | -23.5 | -56.3 | -25.1 | -59.3 | -26.5 | -62.7 | -27.8 | -67.0 | -29.0 | -71.8 |
| 5 | -22.9 | -53.0 | -24.9 | -53.1 | -26.6 | -53.3 | -28.3 | -53.4 | -29.9 | -53.5 |
| 6 | -25.3 | -53.4 | -28.2 | -53.8 | -31.1 | -54.6 | -33.8 | -55.7 | -36.6 | -57.5 |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator1 complete/sawtooth.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 24 | 0.8800 to 1.2800 | 32.5969 | -5.64 | Ramp R-squared 0.0328; fit error 0.1011; reset 54.4 us. | 0.0034 |
| 2 | 48 | 36 | 2.5600 to 2.9600 | 64.9943 | -10.94 | Ramp R-squared 0.6426; fit error 0.1386; reset 49.9 us. | 0.0051 |
| 3 | 60 | 48 | 4.4000 to 4.8000 | 129.9058 | -12.05 | Ramp R-squared 0.9586; fit error 0.0629; reset 44.8 us. | 0.0058 |
| 4 | 72 | 60 | 6.1600 to 6.5600 | 259.9197 | -11.32 | Ramp R-squared 0.9969; fit error 0.0157; reset 42.8 us. | 0.0066 |
| 5 | 84 | 72 | 8.0500 to 8.4500 | 519.2765 | -13.20 | Ramp R-squared 0.9955; fit error 0.0169; reset 40.8 us. | 0.0084 |
| 6 | 96 | 84 | 10.0200 to 10.4200 | 1037.8239 | -14.42 | Ramp R-squared 0.9979; fit error 0.0110; reset 38.1 us. | 0.0106 |
| 7 | 108 | 96 | 12.0400 to 12.4400 | 2067.7365 | -21.03 | Ramp R-squared 0.9991; fit error 0.0075; reset 35.8 us. | 0.0157 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -3.1 | -6.2 | -8.8 | -11.1 | -13.0 | -14.6 | -16.1 | -17.4 | -18.5 |
| 2 | 0.0 | -5.8 | -10.0 | -13.1 | -15.6 | -17.5 | -19.1 | -20.5 | -21.7 | -22.7 |
| 3 | 0.0 | -7.4 | -11.8 | -14.8 | -17.0 | -18.8 | -20.2 | -21.4 | -22.5 | -23.5 |
| 4 | 0.0 | -7.4 | -11.4 | -14.1 | -16.1 | -17.8 | -19.2 | -20.4 | -21.5 | -22.4 |
| 5 | 0.0 | -6.7 | -10.4 | -13.0 | -15.1 | -16.7 | -18.3 | -19.5 | -20.7 | -21.7 |
| 6 | 0.0 | -6.4 | -10.1 | -12.8 | -15.2 | -17.0 | -19.0 | -20.4 | -22.2 | -23.3 |
| 7 | 0.0 | -6.5 | -10.8 | -14.1 | -17.3 | -19.7 | -22.8 | -24.6 | -27.6 | -29.3 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -19.6 | -20.5 | -21.3 | -22.1 | -22.8 | -23.5 | -24.1 | -24.6 | -25.2 | -25.7 |
| 2 | -23.6 | -24.5 | -25.2 | -25.9 | -26.5 | -27.2 | -27.7 | -28.2 | -28.7 | -29.2 |
| 3 | -24.4 | -25.1 | -25.9 | -26.5 | -27.2 | -27.8 | -28.3 | -28.8 | -29.3 | -29.8 |
| 4 | -23.3 | -24.1 | -24.9 | -25.6 | -26.3 | -26.9 | -27.5 | -28.0 | -28.7 | -29.1 |
| 5 | -22.9 | -23.7 | -24.7 | -25.4 | -26.5 | -27.0 | -28.1 | -28.5 | -29.6 | -30.0 |
| 6 | -25.1 | -26.0 | -27.8 | -28.6 | -30.4 | -30.9 | -32.8 | -33.2 | -35.0 | -35.9 |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator1 complete/pulsePW2.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 24 | 0.7300 to 1.1300 | 32.5933 | -5.83 | Positive duty 59.72%; minority 40.28%. | 0.0021 |
| 2 | 48 | 36 | 2.4500 to 2.8500 | 65.0030 | -10.71 | Positive duty 57.35%; minority 42.65%. | 0.0027 |
| 3 | 60 | 48 | 4.1600 to 4.5600 | 129.9179 | -11.88 | Positive duty 43.35%; minority 43.35%. | 0.0025 |
| 4 | 72 | 60 | 5.8500 to 6.2500 | 259.9468 | -11.14 | Positive duty 43.56%; minority 43.56%. | 0.0033 |
| 5 | 84 | 72 | 7.8200 to 8.2200 | 519.3359 | -13.00 | Positive duty 43.62%; minority 43.62%. | 0.0058 |
| 6 | 96 | 84 | 9.6600 to 10.0600 | 1037.9426 | -14.22 | Positive duty 43.62%; minority 43.62%. | 0.0093 |
| 7 | 108 | 96 | 11.4700 to 11.8700 | 2067.9657 | -20.84 | Positive duty 43.49%; minority 43.49%. | 0.0131 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -8.5 | -8.9 | -9.9 | -21.7 | -13.0 | -29.4 | -17.0 | -21.8 | -22.8 |
| 2 | 0.0 | -11.9 | -12.5 | -15.1 | -23.3 | -17.9 | -40.6 | -21.0 | -29.0 | -25.1 |
| 3 | 0.0 | -14.5 | -13.8 | -17.2 | -23.3 | -19.2 | -39.6 | -21.6 | -32.2 | -24.9 |
| 4 | 0.0 | -15.1 | -13.1 | -16.7 | -21.7 | -18.3 | -35.9 | -20.4 | -33.1 | -23.4 |
| 5 | 0.0 | -14.6 | -11.9 | -15.7 | -20.3 | -17.2 | -33.6 | -19.4 | -33.4 | -22.6 |
| 6 | 0.0 | -14.3 | -11.6 | -15.6 | -20.3 | -17.6 | -34.3 | -20.5 | -34.6 | -24.5 |
| 7 | 0.0 | -14.3 | -12.4 | -16.7 | -23.0 | -20.5 | -41.7 | -25.7 | -37.8 | -32.8 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -20.6 | -34.7 | -21.5 | -33.2 | -24.3 | -26.9 | -29.7 | -25.3 | -46.1 | -26.0 |
| 2 | -26.1 | -31.6 | -25.7 | -47.1 | -27.0 | -35.0 | -29.9 | -30.9 | -35.6 | -29.8 |
| 3 | -27.8 | -30.1 | -26.7 | -40.8 | -27.3 | -40.5 | -29.4 | -33.4 | -33.2 | -31.1 |
| 4 | -27.4 | -28.0 | -26.0 | -36.5 | -26.4 | -45.5 | -28.1 | -34.2 | -31.3 | -31.2 |
| 5 | -27.3 | -27.2 | -26.0 | -35.2 | -26.5 | -50.6 | -28.4 | -35.9 | -31.8 | -32.9 |
| 6 | -29.5 | -30.2 | -29.2 | -39.5 | -30.9 | -50.1 | -34.0 | -41.0 | -38.9 | -40.1 |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator1 complete/pulsePW3.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 24 | 0.7300 to 1.1300 | 32.5953 | -5.72 | Positive duty 75.49%; minority 24.51%. | 0.0027 |
| 2 | 48 | 36 | 2.5800 to 2.9800 | 65.0070 | -10.60 | Positive duty 42.25%; minority 42.25%. | 0.0036 |
| 3 | 60 | 48 | 4.4300 to 4.8300 | 129.9320 | -11.70 | Positive duty 27.97%; minority 27.97%. | 0.0032 |
| 4 | 72 | 60 | 6.2200 to 6.6200 | 259.9722 | -10.98 | Positive duty 28.08%; minority 28.08%. | 0.0034 |
| 5 | 84 | 72 | 8.0200 to 8.4200 | 519.3791 | -12.86 | Positive duty 28.07%; minority 28.07%. | 0.0063 |
| 6 | 96 | 84 | 9.8800 to 10.2800 | 1038.0229 | -14.08 | Positive duty 28.09%; minority 28.09%. | 0.0093 |
| 7 | 108 | 96 | 11.7800 to 12.1800 | 2068.1034 | -20.72 | Positive duty 27.97%; minority 27.97%. | 0.0129 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | -0.2 | -7.8 | -19.9 | -9.7 | -11.1 | -21.4 | -20.0 | -15.2 | -18.2 |
| 2 | 0.0 | -3.3 | -12.7 | -21.7 | -14.2 | -16.4 | -29.0 | -23.0 | -19.6 | -23.7 |
| 3 | 0.0 | -5.2 | -15.4 | -22.1 | -15.5 | -17.9 | -32.9 | -23.2 | -20.5 | -25.3 |
| 4 | 0.0 | -5.3 | -15.4 | -20.7 | -14.4 | -17.0 | -34.2 | -21.6 | -19.4 | -24.8 |
| 5 | 0.0 | -4.6 | -14.5 | -19.3 | -13.2 | -16.1 | -34.8 | -20.5 | -18.6 | -24.4 |
| 6 | 0.0 | -4.2 | -14.3 | -19.1 | -13.3 | -16.4 | -35.4 | -21.6 | -20.0 | -26.2 |
| 7 | 0.0 | -4.4 | -14.7 | -20.9 | -15.5 | -19.3 | -35.9 | -27.3 | -26.2 | -32.7 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -38.4 | -21.1 | -19.1 | -24.5 | -32.9 | -22.3 | -22.5 | -31.9 | -29.0 | -23.6 |
| 2 | -39.3 | -24.1 | -23.5 | -31.1 | -32.1 | -25.5 | -27.3 | -43.2 | -30.0 | -27.3 |
| 3 | -36.7 | -24.3 | -24.4 | -34.1 | -30.9 | -25.9 | -28.8 | -52.2 | -29.5 | -28.0 |
| 4 | -33.7 | -23.0 | -23.6 | -35.1 | -29.0 | -24.9 | -28.6 | -45.5 | -28.2 | -27.6 |
| 5 | -32.2 | -22.4 | -23.5 | -36.3 | -28.7 | -25.2 | -29.5 | -43.1 | -29.0 | -28.9 |
| 6 | -34.7 | -25.3 | -26.8 | -39.0 | -33.3 | -30.1 | -34.6 | -49.5 | -35.8 | -36.3 |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator1 complete/pulsePW4.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 24 | 0.7000 to 1.1000 | 32.5995 | -5.50 | Positive duty 76.26%; minority 23.74%. | 0.0035 |
| 2 | 48 | 36 | 2.4300 to 2.8300 | 65.0139 | -10.42 | Positive duty 15.01%; minority 15.01%. | 0.0040 |
| 3 | 60 | 48 | 4.2700 to 4.6700 | 129.9367 | -11.63 | Positive duty 15.01%; minority 15.01%. | 0.0032 |
| 4 | 72 | 60 | 6.0000 to 6.4000 | 259.9817 | -10.91 | Positive duty 14.94%; minority 14.94%. | 0.0036 |
| 5 | 84 | 72 | 7.7700 to 8.1700 | 519.3985 | -12.79 | Positive duty 14.90%; minority 14.90%. | 0.0075 |
| 6 | 96 | 84 | 9.7500 to 10.1500 | 1038.0591 | -14.02 | Positive duty 14.88%; minority 14.88%. | 0.0102 |
| 7 | 108 | 96 | 11.6900 to 12.0900 | 2068.1820 | -20.65 | Positive duty 15.11%; minority 15.11%. | 0.0135 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | 2.3 | 1.1 | -1.7 | -6.2 | -14.3 | -25.9 | -14.3 | -11.6 | -11.6 |
| 2 | 0.0 | -0.7 | -3.1 | -6.6 | -11.4 | -19.7 | -30.3 | -19.0 | -16.3 | -16.1 |
| 3 | 0.0 | -2.4 | -5.1 | -8.4 | -13.0 | -21.2 | -31.8 | -19.9 | -17.1 | -16.8 |
| 4 | 0.0 | -2.4 | -4.6 | -7.6 | -12.1 | -20.3 | -30.7 | -18.7 | -15.9 | -15.7 |
| 5 | 0.0 | -1.7 | -3.6 | -6.5 | -10.9 | -19.3 | -29.5 | -17.7 | -15.0 | -14.9 |
| 6 | 0.0 | -1.3 | -3.3 | -6.3 | -10.9 | -19.5 | -30.6 | -18.9 | -16.5 | -16.8 |
| 7 | 0.0 | -1.5 | -3.9 | -7.5 | -12.8 | -21.6 | -37.3 | -24.8 | -23.1 | -24.5 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -13.4 | -17.6 | -27.5 | -26.4 | -19.3 | -17.2 | -17.3 | -19.3 | -24.3 | -38.7 |
| 2 | -17.7 | -21.7 | -31.2 | -31.3 | -23.6 | -21.2 | -21.1 | -23.0 | -27.6 | -41.4 |
| 3 | -18.4 | -22.3 | -32.0 | -32.4 | -24.3 | -21.8 | -21.7 | -23.5 | -28.0 | -42.3 |
| 4 | -17.3 | -21.3 | -31.2 | -31.2 | -23.3 | -20.9 | -20.8 | -22.7 | -27.4 | -42.5 |
| 5 | -16.8 | -20.9 | -31.1 | -31.0 | -23.3 | -21.2 | -21.3 | -23.4 | -28.3 | -42.5 |
| 6 | -19.0 | -23.4 | -33.0 | -35.6 | -28.0 | -26.2 | -26.7 | -29.0 | -33.8 | -44.4 |
| 7 | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable | Unavailable |

### `Oscillator1 complete/pulsePW5.wav`

| Row | Readme note | Sounding MIDI | Window (s) | Pitch (Hz) | Cents | Shape | Cycle residual |
|---|---|---|---|---|---|---|---|
| 1 | 36 | 24 | 0.6700 to 1.0700 | 32.5950 | -5.74 | Positive duty 3.25%; minority 3.25%. | 0.0026 |
| 2 | 48 | 36 | 2.4900 to 2.8900 | 65.0157 | -10.37 | Positive duty 2.43%; minority 2.43%. | 0.0060 |
| 3 | 60 | 48 | 4.2800 to 4.6800 | 129.9411 | -11.57 | Positive duty 1.96%; minority 1.96%. | 0.0048 |
| 4 | 72 | 60 | 6.0800 to 6.4800 | 259.9930 | -10.84 | Positive duty 1.66%; minority 1.66%. | 0.0056 |

| Row | H1 | H2 | H3 | H4 | H5 | H6 | H7 | H8 | H9 | H10 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 0.0 | 3.2 | 3.5 | 3.2 | 2.7 | 2.1 | 1.6 | 1.0 | 0.5 | -0.1 |
| 2 | 0.0 | 0.1 | -0.7 | -1.5 | -2.1 | -2.6 | -3.0 | -3.3 | -3.6 | -3.9 |
| 3 | 0.0 | -1.5 | -2.5 | -3.1 | -3.4 | -3.7 | -3.8 | -4.0 | -4.2 | -4.3 |
| 4 | 0.0 | -1.5 | -2.0 | -2.2 | -2.3 | -2.5 | -2.6 | -2.7 | -2.8 | -2.9 |

| Row | H11 | H12 | H13 | H14 | H15 | H16 | H17 | H18 | H19 | H20 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | -0.6 | -1.1 | -1.7 | -2.3 | -2.8 | -3.5 | -4.1 | -4.8 | -5.6 | -6.4 |
| 2 | -4.2 | -4.5 | -4.8 | -5.1 | -5.3 | -5.7 | -6.0 | -6.3 | -6.7 | -7.1 |
| 3 | -4.5 | -4.6 | -4.8 | -5.0 | -5.2 | -5.4 | -5.6 | -5.8 | -6.1 | -6.3 |
| 4 | -3.1 | -3.2 | -3.4 | -3.6 | -3.7 | -3.9 | -4.2 | -4.4 | -4.6 | -4.9 |

### `Oscillator1 complete/noise.wav`

The 0.2 to 2.9 s window gives a density slope of -0.7902 dB per octave, from 13 Welch frames.

| Band centre (Hz) | Density relative to 1 kHz (dB) | Band power relative to 1 kHz (dB) |
|---|---|---|
| 99.21 | 3.15 | -6.71 |
| 125.00 | 3.67 | -5.31 |
| 157.49 | 3.52 | -4.74 |
| 198.43 | 2.98 | -4.11 |
| 250.00 | 1.91 | -4.06 |
| 314.98 | 1.46 | -3.62 |
| 396.85 | 1.43 | -2.65 |
| 500.00 | 0.61 | -2.45 |
| 629.96 | 0.78 | -1.29 |
| 793.70 | 0.63 | -0.44 |
| 1000.00 | 0.00 | 0.00 |
| 1259.92 | 0.28 | 1.22 |
| 1587.40 | -0.08 | 1.86 |
| 2000.00 | -0.12 | 2.87 |
| 2519.84 | -0.27 | 3.68 |
| 3174.80 | -0.39 | 4.58 |
| 4000.00 | -0.43 | 5.55 |
| 5039.68 | -0.92 | 6.05 |
| 6349.60 | -1.34 | 6.64 |
| 8000.00 | -1.83 | 7.15 |
| 10079.37 | -2.85 | 7.14 |

<!-- end generated recording measurements -->
