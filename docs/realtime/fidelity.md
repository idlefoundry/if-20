# Real-time fidelity

## HI: the REV 1 filters from their own equations, 2026-11-08 (rt-filter-hi-2)

**A HI candidate: its fidelity is held below by named tests; it misses its CPU slice
([cost.md](cost.md#hi-the-rev-1-filters-from-their-own-equations-rt-filter-hi-2)).** The model is
`ms20::hi::rev1` ([filter-hi.md](filter-hi.md)), at 192 kHz (four times 48 kHz), each filter
prewarped. Every figure below holds unchanged, to the digits given, with the optimisation round's
best combination (the period start, `Options::DEFAULT` from 1c5a53c): `rt-filter-hi-2/study/best-tests.log`. The reference is ngspice 47 on omarchy, the lab's bench (`filters::deck_with` of the
high-pass, low-pass and VCA) at `Build::REFERENCE_2026_11_06` and `Trims::REFERENCE_2026_11_06`.
Every test requires that no Newton solve reaches its cap, and fails on NaN, short input or a
missing ngspice under `REQUIRE_NGSPICE=1`. The tests share their bench in `tests/common`.

**Harmonics 1 to 20 at the takes' drive** (`harmonics_at_the_takes_drive_match_ngspice`;
0.25 to 0.45 s, the drive's 259.84 Hz, Hann window). "Own samples" measures the model's 192 kHz
samples directly; "harness" is `compare_drive.py`'s 400 kHz linear resampling, whose own floor is
the drive's 0.021 dB. Largest difference over the twenty, dB:

| Case | LP OUT own samples | SIGNAL OUT own samples | LP OUT harness | SIGNAL OUT harness | Ceilings (own; harness) |
|---|---:|---:|---:|---:|---|
| Default panel, drive 1 | 0.0389 | 0.0458 | 0.0598 | 0.0667 | 0.045, 0.052; 0.065, 0.072 |
| HP 0, LP 7 PEAK 7, drive 1 | 0.0307 | 0.0409 | 0.0516 | 0.0618 | 0.035, 0.046; 0.056, 0.066 |
| HP 3 PEAK 7, LP 6 PEAK 7, drive 2 | 0.0100 | 0.0151 | 0.0307 | 0.0360 | 0.012, 0.018; 0.034, 0.040 |

At LP 5 PEAK 10, drive 2, the filter oscillates by itself beside the drive, so the output is not
periodic in it: only the first harmonic is held (0.0076 dB LP OUT, 0.0100 dB SIGNAL OUT;
ceilings 0.012 and 0.013). With both CUTOFFs and PEAKs at 10 the filters oscillate near 33 kHz,
above the band and the prewarping; only its solves are held. At 384 kHz the harmonics fall about
four times (default 0.013 dB on the harness before prewarping): what remains is the trapezoidal
rule's warping.

**Resonance at every mark** (`resonance_at_every_cutoff_and_peak_mark_matches_ngspice`): each
filter's own small-signal response (the high-pass's from `mixed` to `hp_out`, the low-pass's from
`hp_out` to `lp_out`) by the model's own discrete-time linearisation (`Rev1::small_signal`,
checked against a stepped 10 uV sine to 4e-5 by `small_signal_matches_a_small_sine`) against
ngspice's AC analysis at the same operating point, 400 points a decade then 401 about the
feature. The feature is the resonant peak where it stands 3 dB over the passband, else the -3 dB
corner (`rev1::feature`), between 20 Hz and 20 kHz. ngspice holds the shared rail (C25's node)
at its operating point here, as the linearisation does; its motion moves a 50 Hz peak 0.52 cent
(HP 2 PEAK 7, 49.565 against 49.550 Hz), and the stepped model keeps it. Model minus ngspice:

| Filter | Mark | PEAK 0 (cents, dB) | PEAK 7 | PEAK 10 |
|---|---|---|---|---|
| HP | 2 | corner 74.7 Hz: -0.001, 0.000 | peak 49.6 Hz: -0.009, 0.000 | peak 56.7 Hz: -0.028, 0.000 |
| HP | 4 | corner 424 Hz: 0.000, 0.000 | peak 254 Hz: +0.012, 0.000 | peak 291 Hz: -0.013, 0.000 |
| HP | 6 | corner 1997 Hz: -0.004, 0.000 | peak 1373 Hz: +0.031, 0.000 | peak 1572 Hz: +0.013, 0.000 |
| HP | 8 | corner 5774 Hz: -0.001, 0.000 | peak 7221 Hz: +0.273, +0.001 | peak 8342 Hz: -1.356, +0.001 |
| LP | 0 | corner 24.9 Hz: -0.028, +0.001 | corner 22.6 Hz: +0.006, 0.000 | corner 22.5 Hz: +0.042, -0.002 |
| LP | 2 | corner 34.7 Hz: -0.116, +0.001 | peak 54.3 Hz: -0.059, +0.005 | corner 67.3 Hz: -0.131, 0.000 |
| LP | 4 | corner 129 Hz: -0.192, +0.001 | peak 290 Hz: +0.050, 0.000 | corner 346 Hz: -0.029, 0.000 |
| LP | 6 | corner 678 Hz: -0.044, 0.000 | peak 1572 Hz: +0.076, 0.000 | corner 1872 Hz: -0.073, 0.000 |
| LP | 8 | corner 3589 Hz: -0.006, 0.000 | peak 8133 Hz: +0.384, 0.000 | corner 9916 Hz: -3.336, -0.002 |

HP mark 0's features lie below 20 Hz. At mark 10 the resonances lie above the band (28.6 and
33.0 kHz high-pass, 30.2 kHz low-pass in ngspice) and above the prewarping's 20 kHz: the
high-pass's corners there are 17 to 28 cents sharp, the low-pass's PEAK 0 corner (13.4 kHz)
+0.011 cent. At PEAK 10 a filter is prewarped at its oscillation, not its small-signal feature,
which puts mark 8's 1.4 and 3.3 cents off. Ceilings: 0.6 cent and 0.007 dB on every feature at
marks 0 to 8, 3.5 cents at mark 8 PEAK 10. The largest response difference in each filter's band
(20 Hz to 20 kHz, within 20 dB of its largest level) is 0.161 dB high-pass (ceiling 0.18) and
0.643 dB low-pass (0.7), both near 20 kHz where the warping away from the prewarped frequency
lies; 0.366 dB at mark 10 (0.4).

**Self-oscillation** (`self_oscillation_pitch_matches_ngspice`): each filter at PEAK 10 kicked
by 10 mV for 10 us, its pitch from 0.4 to 0.5 s by rising zero crossings, model minus ngspice:

| Filter | Mark 2 | Mark 4 | Mark 6 | Mark 8 |
|---|---|---|---|---|
| LP | 52.54 Hz: -0.140 cent, +0.009 dB | 276.6 Hz: -0.010, +0.009 | 1523 Hz: +0.301, +0.009 | 8782 Hz: +7.354, +0.149 |
| HP | 48.10 Hz: -0.018, +0.005 | 242.6 Hz: +0.011, +0.006 | 1324 Hz: +0.231, +0.006 | 7650 Hz: +5.515, +0.129 |

Marks 2 to 6 are within the brief's cent (ceiling 0.4 cent, 0.012 dB). Mark 8 is a recorded
shortfall (ceilings 8 and 6 cents, 0.17 and 0.15 dB): the oscillation's clipped harmonics, from
17 kHz up, are warped past the prewarping. At 384 kHz mark 8 is +2.7 and +2.1 cents.

**The VCA's law** (`vca_law_matches_ngspice`): the gain from LP OUT to SIGNAL OUT at 1 kHz,
eg2_vca from 0.5 to 10 V (-38.97 to +3.15 dB), within 2.4e-5 dB of ngspice's (ceiling 2e-4).

**Controls moving** (`a_cutoff_sweep_follows_ngspice`): EG2 sweeps the low-pass (LP 3, PEAK 7,
EG depth 10) from 0 to 8 V over 0.3 s under the takes' drive; each 10 ms window's level is
within 0.0441 dB of ngspice's (ceiling 0.05), and the waveforms' difference is at least 23.6 dB
under the window (ceiling 22): under modulation the prewarping stays the knob's.

**The solver and its approximations:**

| Check | Found | Ceiling | Test |
|---|---:|---:|---|
| Analytic Jacobians against central differences, scaled by each row's largest | 2.8e-10 | 2e-5 | `analytic_jacobians_match_central_differences` |
| Newton tolerance 1e-5 V against 1e-12 V, the outputs' largest difference over their range | 1.7e-7 | 3e-7 | `newton_tolerance_changes_nothing_measurable` |
| Q1's open-emitter junction against the transistor: current; charge | 1e-6; 1e-5 | the same | `open_emitter_is_the_transistor_with_no_emitter_current` |
| The diode pair against two kit diodes | 1e-12 | 1e-12 | `pair_matches_two_kit_diodes` |
| The op-amps' input stage, largest `gm vd / imax` (its `tanh` 3.5e-4 from its slope); their internal node | 0.032; 1.67 V | 0.05; 10 V | `op_amp_inputs_stay_within_their_linear_range` |
| The interpolator: pass band to 0.4 of its input rate within 2e-3; image | under -94 dB | the same | `the_interpolator` |

The model starts at the circuit's operating point with its input at the drive's first value, as
ngspice's transient does; its own equations then drift by under 0.3 mV at LP OUT over 0.2 s (its
DC differs from the kit's operating point by microvolts, which the coupling capacitors' slow
modes carry). The [listening page](https://[tailnet-host-redacted]:8443/rt-filter-hi-2.html)
has two labelled pairs (LP 7 PEAK 7, and the EG2 sweep), the model through its production
decimator beside ngspice; its files were fetched from the Windows machine (`DESKTOP-KHN6H8K`),
their SHA-256 and PCM headers checked against the staged ones.

Reproduce with `REQUIRE_NGSPICE=1 cargo test -p ms20 -- --nocapture` (`MS20_HI_NATIVE` sets the
studies' rate).


## REV 1 filter cost-first candidate, 2026-11-08

**Status: rejected at the cost gate.** This is a fixed-panel prototype, not an accepted HI
quality mode. Its circuit reduction and measured cost are in [cost.md](cost.md#hi-the-rev-1-filters).
The results below qualify one native-rate smoke comparison only.

The reference is ngspice 47 on omarchy, through the lab's `filters::deck_with` for HP, LP and
the default VCA, at `Build::REFERENCE_2026_11_06` and `Trims::REFERENCE_2026_11_06`. The bench's
input is replaced by the calibration's repeating drive, as `filter_drive` does. The period
fixture and provenance are in `crates/ms20/tests/fixtures/rt-filter-hi-period.*`.

The case is HP CUTOFF 0, HP PEAK 0, LP CUTOFF 7, LP PEAK 7, VOLUME 10, drive scale 1, with the
VCA held at 5 V. Both runs last 0.45 s. The last 0.2 s, excluding 0.1 ms at either end, is
interpolated at 400 kHz and measured with a Hann window at harmonics 1 to 20 of 259.8415 Hz.
This follows `scripts/realtime/compare_drive.py`; the Rust test independently implements the
measurement. The candidate is measured at 192 kHz before decimation. The drive's own error
shows the comparison's interpolation floor; it has not been subtracted from either output.

| Measure | Found | Regression ceiling | Named test or gate |
|---|---:|---:|---|
| Drive, largest absolute harmonic error | 0.020945131 dB | 0.024 dB | `lp_seven_peak_seven_drive_one_has_bounded_harmonic_error_against_ngspice` |
| LP OUT, largest absolute harmonic error | 0.036142209 dB | 0.041 dB | Same test. |
| SIGNAL OUT, largest absolute harmonic error | 0.033465167 dB | 0.038 dB | Same test. |
| Capped solves in that comparison | 0 | 0 | Same test, including the rounds counter. |
| Selected nonlinear devices' Jacobians, largest scaled entry error | 4.846501e-6 | 6e-6 | `selected_device_jacobians_match_central_differences` |
| Both CUTOFFs and PEAKs 10, drive 2, capped solves | 1 | 0 required | Failed. `high_cutoff_peak_ten_is_rejected_at_the_solver_cap` enforces rejection, not acceptance. |

The Jacobian test uses central differences at the operating point and with both controls
shifted by +/-20 mV, with a 10 uV difference step. It divides each error by the larger of the
analytic entry's magnitude and a 1e-10 S or 1e-17 F floor. These are device Jacobians; a separate
finite-difference check of the kit's assembled Newton matrix has not been added here.
`filter_fidelity_measurements_reject_short_nonfinite_and_silent_inputs` checks the scorer's
failure paths and a known sine. Missing ngspice is fatal with `REQUIRE_NGSPICE=1`; version 47,
finite complete vectors, window coverage and zero accepted solver caps are required.

The resonance frequency/level matrix at CUTOFF 0, 2, 4, 6, 8 and 10 and PEAK 0, 7 and 10,
self-oscillation pitch, the VCA gain sweep, other drive levels, the complete decimated
response, and moving EG2/MG controls remain unqualified. No Reference resonance, pitch or
linear-network tolerance is claimed. Control changes currently require a new preparation;
state-preserving control-rate updates and their cost are unfinished. Bias/buffer linearisation
and algebraic folding of fast modes are explicit approximations, not certified exact networks.

## Checks and evidence

Fmt and `cargo clippy --offline --workspace --all-targets -- -D warnings` pass. All nine
`ms20` tests pass in debug with `REQUIRE_NGSPICE=1`. The required
`REQUIRE_NGSPICE=1 cargo test --offline --workspace` exits 101 at
`retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`:
the retained deck hash is `240d4b35975c5f9300fbde917ab1f943a8e41285387c3723362cd289ab341e00`,
but the current deck hashes to `e3adf0d676f44c7df318031c6a83e85ecbeb0d3429c719991fc7b99bc7096130`.
Cargo stops there after 135 passes, one failure and one existing ignored test; later binaries
are not certified by this run. The test, its inputs and the two reference crates are unchanged
from this task's base `430ffb4`. The failure is outside this worker's scope; no reference
evidence or tolerance was changed. See [the retained evidence](rt-filter-hi/README.md).

Reproduce the new fidelity checks with:

```sh
REQUIRE_NGSPICE=1 cargo test --offline -p ms20 --test hi_filter -- --nocapture
```

The [private listening page](https://[tailnet-host-redacted]:8443/rt-filter-hi.html) has a
labelled diagnostic A/B at this one setting, using the same native outputs. The files repeat
fifty measured periods to three seconds, remove DC, resample to 48 kHz and apply one shared
gain and end fades. They are not whole voice or production-decimator renders. The page,
records and both audio files were fetched and their hashes and PCM headers checked from
the Windows machine, `DESKTOP-KHN6H8K`, after staging with `scripts/publish-listening.sh`.
