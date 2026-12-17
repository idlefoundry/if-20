# ngspice reference portability on Ubuntu 22.04

On the x86-64 laptop, I reproduced Linux CI job 146318421588 in Ubuntu 22.04 using the MG
lane's ngspice 47 build. It used GCC 11.4.0, `CFLAGS="-m64 -O2"`,
`LDFLAGS="-m64"`, `--with-x` and `--enable-cider`. The x86-64 laptop's native Arch build
also used ngspice 47. Both builds selected SPARSE 1.3 by default.

## Oscillator transient aborts

The five original decks below completed on Arch and aborted on Jammy. The first
three are ideal-CV VCO 1 section decks. The last two are 2026-11-23 whole-voice
decks with `tran 2u 220m 0 2u`.

| Failing test | Deck | Jammy abort |
|---|---|---|
| `shapers_match_ngspice` | Original calibration, C-3, two ladder sections, PW 0.5. `tran 9.550374e-7 1.022921 1.0 9.550374e-7`. | Q1, 0.405466 s, 1.1938 × 10⁻¹⁸ s. |
| `ref23_vco1_at_c4_with_pw_half_matches_ngspice` | Ref23 C-4, one section, PW 0.5. `tran 2.399446e-7 1.005759 1.0 2.399446e-7`. | Q5, 0.305191 s, 2.99931 × 10⁻¹⁹ s. |
| `vco1_pitch_from_its_cv_matches_ngspice_at_every_scale` | Original C-3, one section, CV 4.191404469946773 V. `tran 4.784533e-7 0.5114829 0.5 4.784533e-7`. | Q5, 0.109584 s, 5.98067 × 10⁻¹⁹ s. |
| `voice_hi_modulation_active_matches_ngspice` | Modulated saw note. | VCO 1 Q5, 0.173964 s, 2.5 × 10⁻¹⁸ s. |
| `voice_hi_resonant_eg2_filter_sweep_matches_ngspice` | Resonant EG2 sweep. | VCO 2 Q8, 0.189648 s, 2.5 × 10⁻¹⁸ s. |

Q1 is the J2SK30AGR ramp buffer. Q5 and Q8 are the J2SK30AO cascodes that
load the ramps through their discharge paths. The three isolated-deck traces
stop on the rising edge of the regenerative reset at about 8.15 V. The shaper
trace reaches about 190 V/µs, and the pitch trace's final accepted step is 7.3 fs.
Arch resolves the C-4 reset with a minimum accepted interval near 3 ps. The
whole-voice traces likewise stop on rising reset edges, at about 10.21 V on
VCO 1 and 10.51 V on VCO 2. The exact rounding differences between the two
builds remain undetermined.

### Shapers and pitch

KLU completes all three isolated decks at the original maximum steps and at
half those steps on Jammy. The decks keep their original starts and Gear
settings. Raising the Newton iteration cap from 10 to 50 left the C-4 SPARSE
abort identical. Halving the SPARSE step worked on Jammy, but at one quarter
the C-3 deck failed again at Q1 at 0.978497 s. The C-4 half-step deck also failed
on Arch at Q5 at 0.159304 s.

The spectral comparison uses the test's settled-period integration, its
20 kHz and twentieth-harmonic limits, and its 60 dB inclusion threshold.
The columns are maximum absolute harmonic differences.

| Comparison | Saw | Triangle | Pulse |
|---|---:|---:|---:|
| C-3, original Arch SPARSE to Jammy KLU | 0.000001 dB | 0.000023 dB | 0.000406 dB |
| C-3, Jammy KLU to a 477.5187 ns cap | 0.000027 dB | 0.000304 dB | 0.003445 dB |
| C-4, original Arch SPARSE to Jammy KLU | <0.000001 dB | 0.000007 dB | 0.000090 dB |
| C-4, Jammy KLU to a 119.9723 ns cap | 0.000030 dB | 0.000485 dB | 0.016650 dB |

Here are the model-to-reference errors in saw, triangle and pulse order, in dB.
The original Jammy decks aborted before the scoring window.

| Deck | Original Arch | Patched Arch | Patched Jammy | Ceilings |
|---|---:|---:|---:|---:|
| C-3 | 0.0055 / 1.1833 / 0.1551 | 0.0055 / 1.1833 / 0.1548 | 0.0055 / 1.1833 / 0.1547 | 0.02 / 1.25 / 0.17 |
| C-4 | 0.0151 / 2.7547 / 0.0832 | 0.0151 / 2.7547 / 0.0833 | 0.0151 / 2.7547 / 0.0833 | 0.02 / 2.9 / 0.1 |

In the pitch deck, Arch SPARSE measured 1,045.026090694 Hz and Jammy KLU
measured 1,045.026093745 Hz. The 239.2267 ns KLU refinement moved the reference
by 0.005708 cent. The patched model errors are +0.01322 cent on Arch and
+0.01321 cent on Jammy against the existing 0.05-cent ceiling.

### Whole voice

The modulated note uses a 0.5 µs cap with SPARSE on both hosts. KLU completed
from an invalid −6.46 V filter supply, which the existing operating-point
check rejected. SPARSE at 0.5 µs starts at −12.949 V. The patched RMS error
is +0.91 dB on Arch and +0.30 dB on Jammy, with +0.5 cent pitch error on both.
Arch originally measured +0.26 dB and +1.6 cents. Halving the Jammy cap changes
reference RMS by 0.271 dB and mean pitch by 0.591 cent against guards of
2 dB and 40 cents.

The resonant sweep retries once at 0.5 µs after an ngspice timestep collapse
reported at VCO 2 Q8. The original Arch run remains the reference there.
A global change to 0.5 µs on Arch started the nearly unison oscillators
0.079 ms apart in the early attack window instead of 0.725 ms apart. The mixed
RMS increased from 0.410 V to 0.452 V with nearly the same EG2 contour.
That phase change breaks the existing 2.5 dB RMS guard.

The final RMS errors across the three sweep windows are −1.85, +0.30 and
+1.12 dB on Arch and −2.17, +0.08 and +0.74 dB on Jammy. Halving the Jammy
retry cap moves reference RMS by 0.569, 0.681 and 0.514 dB. Phase sensitivity
still makes the finer deck's early-attack comparison exceed the model guard.
The retry uses the verified 0.5 µs cap and keeps the original full duration,
operating-point check and model comparisons.

## ESP converter and patch hashes

At 1 kHz, `esp_converter_tracks_settled_points_below_the_manual_cv_ceiling`
ran the original 0.4 V peak tone with `tran 5u 400m 0 5u`. Jammy kept 200 pulses
per 100 ms window, but the shortest IC2.c timing pulse moved from 250.14 to
254.58 µs. The resulting CV moved by 1.915917 mV. Arch moved by 0.416106 mV.

A 0.3125 µs maximum step resolves the 1 kHz pulse timing. The patched final
means and settling differences are 7.345003045 V and −0.450373 mV on Arch,
and 7.345342334 V and +0.144618 mV on Jammy. A 0.15625 µs refinement measured
7.344805763 V and −0.064727 mV, a final-mean change of 0.537 mV. Every measured
window retains 200 pulses and the settling guard remains 1 mV.

For `retained_manual_gates_match_current_decks_with_only_inactive_esp_metadata_changed`,
Jammy's glibc 2.35 altered four of 4,803 generated PWL voltages in each of
`steam`, `sample-hold` and `pink-audio`, by at most 8.674 × 10⁻¹⁹ V compared
with Arch glibc 2.44. Every other byte agrees. All three Jammy variants
completed their original 25 ms gates. GNU/Linux still requires an exact full
digest from the archived or measured Jammy deck as well as the existing
noise-free deck hash.

## Verification

The first combined Jammy release sweep used
`cargo test --offline -p ms20 -p ms20-lab -p ms20-circuit --release --no-fail-fast -- --nocapture`.
Its `ms20` portion finished at 248 passes and the two whole-voice failures.
The shaper and pitch fixes were in place by the time it reached those
binaries. I replayed the unmodified shaper decks and ran the unmodified pitch
target separately. The parallel `ms20-lab` and `ms20-circuit` sweep finished
at 213 passes, three failures and one existing ignored calibration test.
I stopped the duplicated lab portion of the combined command after its
`ms20` tests finished.

The third lab failure was the recordings driver in the local container, which
lacked Python. CI already runs Python for the notices check. I supplied the x86-64 laptop's
existing standalone Python 3.12.16 inside the container and reran the target.
The repository's existing private-recordings setting still applies.

The sweeps and targeted reruns account for 250 passing `ms20` tests and
216 passing `ms20-lab` tests plus one existing ignored test. The
`ms20-circuit` package declares zero tests. All seven Jammy-specific code
failures listed above are resolved.

Both hosts used Rust 1.97.1, `REQUIRE_NGSPICE=1` and `IF20_NO_TIMING_LIMITS=1`.
The following targeted release commands also used `--offline` and
`-- --nocapture`.

| Command | Jammy passes | Arch passes |
|---|---:|---:|
| `cargo test -p ms20 --release --test shapers` | 3 | 3 |
| `cargo test -p ms20 --release --test vco_pitch` | 4 | 4 |
| `cargo test -p ms20 --release --test voice_hi` | 4 | 4 |
| `cargo test -p ms20-lab --release --test esp` | 8 | 8 |
| `cargo test -p ms20-lab --release --test patches` | 13 | 13 |
| `cargo test -p ms20-lab --release --test recordings` | 15 | 15 |

Arch debug runs passed `shapers` (3), `vco_pitch` (4), `voice_hi` (4), `esp`
(8) and the retained manual gate hash test (1).
`cargo fmt --all -- --check` and
`cargo clippy --offline --workspace --all-targets -- -D warnings` passed.
