# Convergence of the block chain

The current D45 study stops with an incomplete chain. Control timing is proved at L1,
oscillators have an L3 preview but no reference, and filters collapse. Output has no
complete recorded filter input. No default note WAV or final-output comparison exists.
The first two whole-voice studies remain below as history.

All runs use omarchy, ngspice 47, Gear order 2, unchanged device cards and factory trims,
ideal rails, nice 19 and idle I/O priority through plugin-kit-spice's slots and timing lock.
Each simulation has a 1200 CPU-second bound. Analysis time is ngspice's reported CPU time;
wall time includes parsing and slot waits. Group child CPU was not separately measured.
The exact dense decks and native rawfiles remain in the local ignored cache; compact
hashes, solver records, logs and measurements are in `docs/work/block-chain-study`.
Run `python docs/work/block-chain-study/summarise.py` to regenerate this section.

The groups and passive loading approximations are in [block-chain.md](block-chain.md).
Every replay includes every accepted upstream time point with round-trip precision.
The per-group ladder holds the L1 single-VCO upstream runs fixed, including their native
reset jitter. VCO2's mixer level is zero, while both oscillators and the ring stay connected.
This tests a group's response to those recorded inputs; it does not prove a final chain
using different upstream settings or any modulated patch.

D28 holds the previous key until 20 ms and completes release at 20.010 ms. The study key
press is 70.014 ms, held for 120 ms, with a 300 ms total trace. No IC, UIC or oscillator kick
is added. Start guards are checked after the previous release, with the same native
ten-cycle 0.1 percent oscillator limit and 10 ms envelope settling confirmations.

D40 requires both period errors within 58 ppm, every applicable envelope time within
0.1 percent, each of ten harmonics within 0.1 dB and aligned residual at most -60 dB.
Preview requires periods within one cent, residual at most -40 dB and start guards.
Control comparisons use envelope times only. Oscillators use both native ramp periods
and single-VCO `mixed` audio; filters use `lp_out`; output would use `signal_output`.
Audio uses the existing 768 kHz interpolation, 44 kHz low-pass and 96 kHz samples,
twenty measured periods for harmonics and one constant phase offset for aligned residual.
The measurement window is 130.014 to 185.014 ms. All ten errors are tested individually;
tables give their maximum, with full arrays retained in JSON.

## L1 chain against whole voice

Both whole runs finish, but both chain runs stop at filters. The following native period
and envelope results describe the completed prefix. Both whole and chain L1 oscillator
start guards fail, so period and residual differences cannot isolate loading from jitter.

| Case | Node | Whole period, ms | Chain period, ms | Error, ppm | 58 ppm |
| --- | --- | --- | --- | --- | --- |
| plain | vco1_ramp | 1.904768055 | 1.905452069 | 359.106425 | Fail |
| plain | vco2_ramp | 1.900371720 | 1.902393162 | 1063.708541 | Fail |
| single-vco | vco1_ramp | 1.904763890 | 1.905428338 | 348.834876 | Fail |
| single-vco | vco2_ramp | 1.901425634 | 1.901764367 | 178.146695 | Fail |

| Case | Envelope | Attack error, % | Decay error, % | Release error, % |
| --- | --- | --- | --- | --- |
| plain | eg2_vca | 0.000448 | 0.041122 | 0.000070 |
| plain | eg2_vcf | 0.002476 | 0.047223 | 0.000048 |
| plain | eg1_vco | 0.000166 | — | 0.001067 |
| single-vco | eg2_vca | 0.000455 | 0.040966 | 0.000076 |
| single-vco | eg2_vcf | 0.002144 | 0.046789 | 0.000040 |
| single-vco | eg1_vco | 0.000135 | — | 0.001065 |

The oscillator-stage `mixed` diagnostic has maximum harmonic error 0.076125 dB and residual -20.035274 dB. These are not the requested final-output measures. `signal_output` harmonics and residual are unavailable; missing comparisons cannot validate the cuts.

The default cut voltages at 130.014 ms are:

| Cut | Whole, V | Chain, V | Chain minus whole, V |
| --- | --- | --- | --- |
| vco1_cv | 4.192105861 | 4.192103946 | -0.000001916 |
| exp_control | -0.000010017 | -0.000004675 | 0.000005341 |
| to_vcf | -2.037425699 | 1.200853006 | 3.238278705 |
| eg2_vcf | 0.038607569 | 0.038207314 | -0.000400254 |
| eg2_vca | 5.001710805 | 5.000954978 | -0.000755826 |

The exponential-control cut omits the two matched-pair base currents. Its 5.341 uV
shift across R38 in parallel with R40 (98.08 ohm) implies about 54.5 nA of omitted load.
The default range currents and BF 570 independently estimate about 55.2 nA:
`(4.1921 V / (2 * 100 kohm) + 4.1921 V / (4 * 100 kohm)) / 570`. At 25 C,
5.341 uV across the exponential pair corresponds to about 208 ppm of current change,
already above 58 ppm. This identifies a loading limitation, but the failing L1 guards
prevent attributing every measured period error to it. A derived active-input linear load
is a proposal for the lead; it was not implemented or simulated after the stop.

The free-running modulation-generator phase differs between whole and control runs.
Default modulation depths are zero, so the 3.238 V snapshot difference is unused here;
this study cannot approve modulated references. The envelope time differences fit the
0.1 percent target; that does not prove the remaining active loading approximations.

## Group ladder and decisions

| Rung | reltol | trtol | Maximum step, us | Role |
| --- | --- | --- | --- | --- |
| L1 | 1e-3 | 7 | 2 | Candidate |
| L3 | 1e-4 | 1 | 2 | Candidate |
| L3h | 1e-4 | 1 | 1 | Candidate |
| L3q | 1e-4 | 1 | 0.5 | Candidate |
| L3e | 1e-4 | 1 | 0.25 | Baseline |
| L5 | 1e-5 | 1 | 0.5 | Information |
| L6 | 1e-6 | 1 | 0.5 | Information |

L3e is the time-refinement baseline. Its self-comparison cannot choose a setting.
L5 and L6 are informational. Reference candidates also need a half-step proof.

### Control

| Rung | Maximum envelope error, % | Guard | Reference candidate | Preview candidate |
| --- | --- | --- | --- | --- |
| L1 | 0.022767 | Pass | Pass | Pass |
| L3 | 0.001729 | Pass | Pass | Pass |
| L3h | 0.000601 | Pass | Pass | Pass |
| L3q | 0.000111 | Pass | Pass | Pass |
| L3e | 0.000000 | Pass | No | No |
| L5 | 0.000446 | Pass | No | No |
| L6 | 0.000777 | Pass | No | No |

### Oscillators

| Rung | VCO1 error, ppm | VCO2 error, ppm | Maximum harmonic error, dB | Residual, dB | Guard | Reference candidate | Preview candidate |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L1 | 292.832515 | 715.766364 | 0.015990 | -34.188013 | Fail | No | No |
| L3 | 23.508468 | 25.372001 | 0.000729 | -56.590509 | Pass | No | Pass |
| L3h | 23.814164 | 24.737256 | 0.000735 | -55.978870 | Pass | No | Pass |
| L3q | 12.895562 | 18.031823 | 0.000340 | -54.765115 | Pass | No | Pass |
| L3e | 0.000000 | 0.000000 | 0.000000 | -195.456330 | Pass | No | No |
| L5 | 3.335265 | 69.367265 | 0.014970 | -53.545852 | Pass | No | No |
| L6 | 2.220057 | 73.412715 | 0.000061 | -61.268343 | Pass | No | No |

Control chooses L1 for envelope timing and preview. Its own 1 us half-step proof
has maximum time error 0.012401 percent, below 0.1 percent, with start guards passing.
Control has no additional target here for free-running modulation-generator phase or DC bias.
Oscillators choose L3 for preview only. Every independent candidate misses the -60 dB
residual target; no reference is selected and no half-step reference proof is added.
L6 meets the residual target but misses VCO2's 58 ppm target and is informational.

### Filters and output

| Run | Outcome | Collapse time, s | Attempted step, s | Named device |
| --- | --- | --- | --- | --- |
| L1-plain-filters | failed | 0.251535 | 2.500e-18 | j2sk94-instance j_hp_ic9_q4 |
| L1-filters | failed | 0.251535 | 2.500e-18 | j2sk94-instance j_hp_ic9_q4 |
| L3-filters | failed | 0.251535 | 2.500e-18 | j2sk94-instance j_lp_ic10_q4 |
| L3h-filters | cancelled | — | — | — |
| L3q-filters | failed | 0.070381 | 6.250e-19 | j2sk94-instance j_hp_ic9_q4 |

Default L1, single-VCO L1 and single-VCO L3 collapsed without an identified cause.
The task's three-experiment stop rule was enacted. L3q was already in flight and also
collapsed; L3h was cancelled at 2026-10-07 22:11:09 UTC, with no final counters or rawfile.
L3e, L5 and L6 were not started. No filter baseline, setting or preview exists.
The named JFET is a diagnostic location, not an established cause. No tolerance,
part, trim or device model was changed in response. Output's entire ladder is unavailable
because it has no complete native upstream filter trace. No half-step proof is possible.

### Cost and native steps

Rejected fraction is rejected / (accepted + rejected). A dash means unavailable,
not zero. Smallest saved steps below are from successful native plots; collapse rows
above report ngspice's attempted step, which is a different quantity.

| Run | Outcome | Analysis CPU s | Wall s | Accepted | Rejected | Rejected % | Smallest saved step, ps |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L1-control | complete | 19.407 | 19.562 | 150561 | 364 | 0.241179 | 16934.328106 |
| L3-control | complete | 20.845 | 21.011 | 154128 | 1750 | 1.122673 | 51.848206 |
| L3h-control | complete | 38.749 | 117.836 | 303751 | 1608 | 0.526593 | 2.045988 |
| L3q-control | complete | 78.148 | 78.707 | 603232 | 1483 | 0.245239 | 1.925127 |
| L3e-control | complete | 153.988 | 155.031 | 1202573 | 1232 | 0.102342 | 25.728475 |
| L5-control | complete | 77.492 | 97.812 | 607617 | 2533 | 0.415144 | 0.428241 |
| L6-control | complete | 80.105 | 80.675 | 617127 | 2751 | 0.443797 | 0.010311 |
| L1-oscillators | complete | 156.757 | 157.459 | 831596 | 33550 | 3.877958 | 5.178871 |
| L3-oscillators | complete | 226.585 | 227.493 | 1259414 | 117357 | 8.524076 | 4.979239 |
| L3h-oscillators | complete | 228.387 | 229.265 | 1260026 | 117572 | 8.534565 | 1.331074 |
| L3q-oscillators | complete | 269.918 | 270.962 | 1540667 | 116900 | 7.052505 | 4.016870 |
| L3e-oscillators | complete | 348.489 | 388.036 | 2111619 | 112486 | 5.057585 | 4.032538 |
| L5-oscillators | complete | 347.414 | 413.957 | 2048557 | 140102 | 6.401271 | 0.596814 |
| L6-oscillators | complete | 586.398 | 588.340 | 3364381 | 169360 | 4.792655 | 0.020304 |
| L1-half-control | complete | 39.208 | 165.299 | 300425 | 288 | 0.095772 | 10000.000000 |
| L1-plain-oscillators | complete | 162.413 | 163.099 | 824699 | 31011 | 3.624008 | 20.160568 |
| L1-plain-filters | failed | 1013.340 | 1014.901 | 3323623 | 235 | 0.007070 | — |
| L1-filters | failed | 1026.040 | 1097.623 | 3367145 | 124 | 0.003683 | — |
| L3-filters | failed | 1040.020 | 1144.694 | 3369767 | 1018 | 0.030201 | — |
| L3q-filters | failed | 109.302 | 110.532 | 942613 | 343 | 0.036375 | — |
| L3h-filters | cancelled | — | — | — | — | — | — |
| whole-L1-plain | complete | 107.610 | 108.098 | 213922 | 32441 | 13.167968 | 77.479967 |
| whole-L1-single-vco | complete | 107.969 | 159.242 | 214195 | 32446 | 13.155153 | 76.156026 |

The complete whole runs used 106.172 and 106.413 child CPU seconds. Filter matrix
loading consumed most reported analysis time; the default L1 filter recorded 3,323,623
accepted points before collapse. This cost and the collapse remain unexplained.

The lab constants retain only control's timing reference and the two available group
previews. `CUTS_VALIDATED` remains false; no whole-chain reference or preview is claimed.
The generic chain runner can accept explicit group settings, but the normal 0.5 s held
note with 1 s release tail was not run and a selected-settings note command remains a gap.
The existing whole-voice reference and preview constants remain unproved.

## Checks

Debug `cargo fmt --all -- --check`, `cargo clippy --offline --workspace --all-targets -- -D warnings`
and `REQUIRE_NGSPICE=1 cargo test --offline --workspace` pass in the worker's own target.
The workspace has 154 passing tests and one pre-existing ignored full factory-calibration
rederivation test. All seven new block-chain tests run, including the 2 ms native chain,
cache corruption, native replay, D40 targets and the translated D28 readiness gate.
The initial recording-provenance failure and its correction are recorded in the study README.

<!-- Whole-voice convergence history. -->
# History: convergence of the calibrated whole voice

The second study records all 28 planned runs: 17 complete, 11 collapse. Total child user plus system cost is 5896.836 CPU s on omarchy. Study status is **no-choice**.

No independent candidate completes every case with its start guards. No reference setting is proved and no half-step simulation is added. The candidate gaps below are the result; no part, device card, trim or tolerance target is changed.

The 0.25 us baseline itself fails in plain, single-vco, bright. Comparisons for those cases are unavailable. Missing comparisons never qualify a setting; absolute measures from completed candidates are retained below.

## Circuit, runs and measurements

The voice uses D35's R169 4.3k, D37's `Trims::FACTORY`, D38's transistor cards, the same thirteen electrically connected sections and ideal +15 V, -15 V and +18 V rails. Every run uses ngspice 47, Gear order 2, nice 19 and idle I/O priority through plugin-kit-spice's four shared slots and shared timing lock. The CPU bound is 1,200 s for each run. Comparisons use only omarchy results. Child CPU includes user and system time; ngspice's reported analysis time is listed separately. Rejected fraction is rejected / (accepted + rejected).

D28's previous key holds through 20 ms and releases by 20.010 ms. The note presses at 70.014 ms and releases from 190.014 to 190.024 ms. Every candidate must have complete finite coverage and pass the existing checks for both oscillators steady and all envelope outputs released before the new key. The hold capacitor's voltage at 20 ms is recorded separately.

Plain keeps the default patch. Single VCO keeps it with VCO2 mixer level 0; both oscillators remain electrically connected and running. Bright uses both highest ranges, sawtooth and open filters. Self-oscillating sets both mixer levels to 0, both filter cutoffs to 5 and low-pass peak to 10, using the complete existing `calibrate::panel(Procedure::LowPass)` factory 7-4 fixture. Its volume is 10, MG controls are 0 and waveforms are pulse and square; both VCOs remain connected.

Both VCO periods use native rising midrange crossings from 130.014 to 185.014 ms. The self-oscillating filter period uses the existing calibration detector at `lp_out`: at least twenty native cycles, midpoint or Schmitt 25/75 percent crossings, and maximum relative period spread 0.1 percent. It rejects silent, non-repeating or drifting traces; a spectral peak alone cannot prove oscillation. Plain envelope times use native voltage crossings at `eg2_vca`, `eg2_vcf` and `eg1_vco`, with measured DC level and polarity and time-weighted baseline and sustain averages. Attack is 10 to 90 percent of the peak excursion; release is 90 to 10 percent of the sustained excursion. Decay is peak to within 10 percent of the peak-to-sustain difference, including EG2's overshoot above sustain. It is not applicable when the difference is at most 1 uV, or for EG1, which has no decay control. A disagreement about decay resolution fails selection.

The resolved native low-pass periods in the D28 window correspond to 633.707170 to 633.738727 Hz. The brief expects about 500 Hz in the factory fixture. This difference is recorded for the lead; no further diagnosis or recalibration is part of this study.

Harmonics and residual use `signal_output` only in the single-VCO and self-oscillating cases, avoiding the two-VCO beat. Audio uses the existing 768 kHz interpolation, 513-tap Blackman low-pass at 44 kHz and 96 kHz samples. Twenty measured periods and an 8192-point phase grid give the first ten absolute harmonic levels in dB re 1 V. Residual alignment over 130.014 to 185.014 ms uses the measured period and one constant phase offset, removes window DC and retains amplitude. Its reference is that case's steady RMS. There is no audio target for plain or bright.

D40 targets are 58 ppm for each measured period, 0.1 percent for every applicable generator time, 0.1 dB for each of ten harmonics, and residual at most -60 dB. Preview requires each period within 1 cent, evaluated as the absolute base-2 log of the period ratio times 1200, residual at most -40 dB and every start guard. L3e is the comparison baseline; its self-comparison cannot select a reference. L0, L1, L3, L3h and L3q are candidates in that order; L5 is informational. A chosen candidate must pass the same targets against its own half step. There is no additional trapezoidal experiment in this brief.

## Rungs

| Rung | reltol | trtol | Maximum step, us | Role |
| --- | --- | --- | --- | --- |
| L0 | 0.001 | 7.0 | 4.00 | Candidate |
| L1 | 0.001 | 7.0 | 2.00 | Candidate |
| L3 | 0.0001 | 1.0 | 2.00 | Candidate |
| L3h | 0.0001 | 1.0 | 1.00 | Candidate |
| L3q | 0.0001 | 1.0 | 0.50 | Candidate |
| L3e | 0.0001 | 1.0 | 0.25 | Baseline |
| L5 | 1e-05 | 1.0 | 0.50 | Information |

## Every run

| Rung | Case | Outcome | Machine | Child CPU s | Analysis time s | Accepted | Rejected | Rejected % | Smallest saved step, ps | Operating point |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | plain | complete | omarchy | 88.939 | 89.160 | 143400 | 33742 | 19.048 | 78.173884 | transient operating-point fallback |
| L0 | single-vco | complete | omarchy | 91.532 | 91.869 | 142919 | 33494 | 18.986 | 77.663570 | transient operating-point fallback |
| L0 | bright | complete | omarchy | 209.474 | 210.405 | 257784 | 90418 | 25.967 | 65.718042 | transient operating-point fallback |
| L0 | self-oscillating | complete | omarchy | 90.149 | 90.399 | 148363 | 36205 | 19.616 | 13.371429 | dynamic gmin stepping |
| L1 | plain | complete | omarchy | 103.284 | 103.498 | 213922 | 32441 | 13.168 | 77.479967 | transient operating-point fallback |
| L1 | single-vco | complete | omarchy | 102.695 | 102.892 | 214195 | 32446 | 13.155 | 76.156026 | transient operating-point fallback |
| L1 | bright | complete | omarchy | 215.240 | 215.907 | 323276 | 88392 | 21.472 | 79.287132 | transient operating-point fallback |
| L1 | self-oscillating | complete | omarchy | 98.690 | 98.883 | 217215 | 34423 | 13.680 | 26.961433 | dynamic gmin stepping |
| L3 | plain | complete | omarchy | 310.894 | 312.136 | 683981 | 136199 | 16.606 | 0.011213 | dynamic gmin stepping |
| L3 | single-vco | complete | omarchy | 268.518 | 271.439 | 593504 | 111432 | 15.807 | 9.906548 | transient operating-point fallback |
| L3 | bright | collapse | omarchy | 67.111 | 67.337 | 138001 | 34084 | 19.806 | 0.004899 | dynamic gmin stepping |
| L3 | self-oscillating | complete | omarchy | 236.393 | 236.848 | 631434 | 123705 | 16.382 | 0.059341 | dynamic gmin stepping |
| L3h | plain | collapse | omarchy | 249.027 | 249.931 | 599393 | 98344 | 14.095 | 0.002276 | dynamic gmin stepping |
| L3h | single-vco | complete | omarchy | 293.643 | 295.473 | 730149 | 107705 | 12.855 | 2.045988 | transient operating-point fallback |
| L3h | bright | complete | omarchy | 403.475 | 406.529 | 992252 | 208058 | 17.334 | 0.010169 | dynamic gmin stepping |
| L3h | self-oscillating | collapse | omarchy | 106.331 | 106.478 | 303054 | 47452 | 13.538 | 0.655552 | dynamic gmin stepping |
| L3q | plain | collapse | omarchy | 337.554 | 339.198 | 862659 | 103816 | 10.742 | 0.007883 | dynamic gmin stepping |
| L3q | single-vco | collapse | omarchy | 1.457 | 1.451 | 1469 | 310 | 17.426 | 0.017937 | transient operating-point fallback |
| L3q | bright | complete | omarchy | 482.156 | 484.011 | 1269670 | 202713 | 13.768 | 0.012407 | dynamic gmin stepping |
| L3q | self-oscillating | complete | omarchy | 333.921 | 335.659 | 1026701 | 112229 | 9.854 | 0.210172 | dynamic gmin stepping |
| L3e | plain | collapse | omarchy | 98.113 | 98.263 | 303289 | 22209 | 6.823 | 0.102682 | dynamic gmin stepping |
| L3e | single-vco | collapse | omarchy | 1.718 | 1.711 | 2573 | 290 | 10.129 | 0.012460 | transient operating-point fallback |
| L3e | bright | collapse | omarchy | 414.699 | 415.479 | 1249639 | 131808 | 9.541 | 0.005190 | dynamic gmin stepping |
| L3e | self-oscillating | complete | omarchy | 479.464 | 480.225 | 1626017 | 111171 | 6.399 | 0.059480 | dynamic gmin stepping |
| L5 | plain | collapse | omarchy | 14.710 | 14.755 | 33216 | 3766 | 10.183 | 0.006631 | dynamic gmin stepping |
| L5 | single-vco | complete | omarchy | 688.083 | 851.490 | 1705684 | 166847 | 8.910 | 0.003400 | dynamic gmin stepping |
| L5 | bright | collapse | omarchy | 29.421 | 29.513 | 57931 | 8214 | 12.418 | 0.003379 | dynamic gmin stepping |
| L5 | self-oscillating | collapse | omarchy | 80.145 | 105.134 | 165426 | 17684 | 9.658 | 0.009829 | dynamic gmin stepping |

## Start guards

| Rung | Case | C6 at 20 ms, V | VCO1 steady, ms | VCO2 steady, ms | EG1 released, ms | EG2 released, ms | Guard |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | plain | 4.194540667 | — | — | — | — | vco1_ramp is not steady over ten cycles: mean-period spread 0.0018381062696883887, cycle-to-cycle change 0.0021647666346709116 |
| L0 | single-vco | 4.194540667 | — | — | — | — | vco1_ramp never meets the ten-cycle 0.1 percent limit |
| L0 | bright | 4.194540667 | — | — | — | — | vco1_ramp is not steady over ten cycles: mean-period spread 0.001854890415682986, cycle-to-cycle change 0.002488938287641629 |
| L0 | self-oscillating | 4.194540853 | — | — | — | — | vco1_ramp is not steady over ten cycles: mean-period spread 0.0009716798476870903, cycle-to-cycle change 0.0016543593941236168 |
| L1 | plain | 4.194540667 | — | — | — | — | vco1_ramp never meets the ten-cycle 0.1 percent limit |
| L1 | single-vco | 4.194540667 | — | — | — | — | vco1_ramp is not steady over ten cycles: mean-period spread 0.0026062873006322818, cycle-to-cycle change 0.0030496470059924174 |
| L1 | bright | 4.194540667 | — | — | — | — | vco2_ramp never meets the ten-cycle 0.1 percent limit |
| L1 | self-oscillating | 4.194540853 | — | — | — | — | vco1_ramp is not steady over ten cycles: mean-period spread 0.001091269013939744, cycle-to-cycle change 0.0017027360429894278 |
| L3 | plain | 4.194540853 | 40.380693 | 40.298370 | 62.725157 | 50.591018 | Pass |
| L3 | single-vco | 4.194540667 | 39.879476 | 39.872298 | 61.804548 | 49.662400 | Pass |
| L3 | bright | — | — | — | — | — | Collapsed; ineligible |
| L3 | self-oscillating | 4.194540853 | 40.612477 | 40.513233 | 62.724840 | 50.590098 | Pass |
| L3h | plain | — | — | — | — | — | Collapsed; ineligible |
| L3h | single-vco | 4.194540667 | 39.880650 | 39.873028 | 61.803446 | 49.662715 | Pass |
| L3h | bright | 4.194540853 | 29.647408 | 24.839009 | 62.720618 | 50.590574 | Pass |
| L3h | self-oscillating | — | — | — | — | — | Collapsed; ineligible |
| L3q | plain | — | — | — | — | — | Collapsed; ineligible |
| L3q | single-vco | — | — | — | — | — | Collapsed; ineligible |
| L3q | bright | 4.194540853 | 30.122579 | 25.059916 | 62.721874 | 50.590021 | Pass |
| L3q | self-oscillating | 4.194540853 | 40.532092 | 39.912563 | 62.720227 | 50.590451 | Pass |
| L3e | plain | — | — | — | — | — | Collapsed; ineligible |
| L3e | single-vco | — | — | — | — | — | Collapsed; ineligible |
| L3e | bright | — | — | — | — | — | Collapsed; ineligible |
| L3e | self-oscillating | 4.194540853 | 40.009224 | 39.915508 | 62.718307 | 50.590164 | Pass |
| L5 | plain | — | — | — | — | — | Collapsed; ineligible |
| L5 | single-vco | 4.194540853 | 40.005886 | 39.909046 | 62.717904 | 50.590188 | Pass |
| L5 | bright | — | — | — | — | — | Collapsed; ineligible |
| L5 | self-oscillating | — | — | — | — | — | Collapsed; ineligible |

## Periods and comparisons against L3e

| Rung | Case | VCO1 ms | VCO2 ms | Filter ms | VCO1 ppm | VCO2 ppm | Filter ppm | Largest harmonic error dB | Residual dB | Targets |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | plain | 1.904746312 | 1.899673803 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0555037, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L0 | single-vco | 1.904656757 | 1.900687602 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000578105, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L0 | bright | 0.954939193 | 0.476965832 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.205403, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L0 | self-oscillating | 1.904528707 | 1.902558469 | 1.578015916 | 28.894 | 1339.794 | 19.042 | 0.109958 | -72.751 | Miss |
| L1 | plain | 1.904768055 | 1.900371720 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0555037, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L1 | single-vco | 1.904763890 | 1.901425634 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000578105, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L1 | bright | 0.955151241 | 0.477077004 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.205403, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L1 | self-oscillating | 1.904967719 | 1.904359564 | 1.577951079 | 259.410 | 2287.732 | 22.047 | 0.063954 | -64.251 | Miss |
| L3 | plain | 1.904301238 | 1.899835019 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0555037, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3 | single-vco | 1.903795774 | 1.899327561 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000578105, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3 | bright | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.205403, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3 | self-oscillating | 1.904300708 | 1.899839815 | 1.577937338 | 90.823 | 91.067 | 30.754 | 0.065693 | -62.854 | Miss |
| L3h | plain | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0555037, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3h | single-vco | 1.903861894 | 1.899405207 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000578105, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3h | bright | 0.954874959 | 0.476830953 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.205403, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3h | self-oscillating | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.118675, timestep = 1.25e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L3q | plain | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0555037, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3q | single-vco | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000578105, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3q | bright | 0.954922021 | 0.476864420 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.205403, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3q | self-oscillating | 1.904436629 | 1.899974343 | 1.577975756 | 19.454 | 20.263 | 6.409 | 0.074950 | -65.186 | Pass |
| L3e | plain | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0555037, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3e | single-vco | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000578105, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3e | bright | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.205403, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L3e | self-oscillating | 1.904473679 | 1.900012844 | 1.577985869 | 0.000 | 0.000 | 0.000 | 0.000000 | -211.650 | Self; baseline |
| L5 | plain | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0555037, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L5 | single-vco | 1.904454542 | 1.899861619 | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000578105, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L5 | bright | — | — | — | — | — | — | — | — | reference measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.205403, timestep = 3.125e-19: trouble with j2sk30ao-instance j_vco1_q5 |
| L5 | self-oscillating | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.0303866, timestep = 6.25e-19: trouble with j2sk30agr-instance j_vco1_q1 |

## Plain generator times and errors against L3e

| Rung | Node | Attack ms | Decay ms | Release ms | Attack error % | Decay error % | Release error % | Resolution |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | eg2_vca | 5.156656534 | 46.145131468 | 3.241871262 | — | — | — | Unavailable or mismatched |
| L0 | eg2_vcf | 5.754374091 | 34.189070100 | 3.241779586 | — | — | — | Unavailable or mismatched |
| L0 | eg1_vco | 1.678423117 | — | 8.638383741 | — | — | — | Unavailable or mismatched |
| L1 | eg2_vca | 5.156932792 | 46.144227367 | 3.241875056 | — | — | — | Unavailable or mismatched |
| L1 | eg2_vcf | 5.754791907 | 34.183075150 | 3.241782852 | — | — | — | Unavailable or mismatched |
| L1 | eg1_vco | 1.678427848 | — | 8.638383209 | — | — | — | Unavailable or mismatched |
| L3 | eg2_vca | 5.156950773 | 46.163260813 | 3.241872955 | — | — | — | Unavailable or mismatched |
| L3 | eg2_vcf | 5.754837770 | 34.191216967 | 3.241781462 | — | — | — | Unavailable or mismatched |
| L3 | eg1_vco | 1.678424591 | — | 8.638290895 | — | — | — | Unavailable or mismatched |
| L3h | eg2_vca | — | — | — | — | — | — | Unavailable or mismatched |
| L3h | eg2_vcf | — | — | — | — | — | — | Unavailable or mismatched |
| L3h | eg1_vco | — | — | — | — | — | — | Unavailable or mismatched |
| L3q | eg2_vca | — | — | — | — | — | — | Unavailable or mismatched |
| L3q | eg2_vcf | — | — | — | — | — | — | Unavailable or mismatched |
| L3q | eg1_vco | — | — | — | — | — | — | Unavailable or mismatched |
| L3e | eg2_vca | — | — | — | — | — | — | Unavailable or mismatched |
| L3e | eg2_vcf | — | — | — | — | — | — | Unavailable or mismatched |
| L3e | eg1_vco | — | — | — | — | — | — | Unavailable or mismatched |
| L5 | eg2_vca | — | — | — | — | — | — | Unavailable or mismatched |
| L5 | eg2_vcf | — | — | — | — | — | — | Unavailable or mismatched |
| L5 | eg1_vco | — | — | — | — | — | — | Unavailable or mismatched |

## Gaps against the targets

Positive values exceed the target; negative values are margin. Period gaps are ppm, envelope gaps are percentage points, harmonic and residual gaps are dB. Not applicable measures are shown as —; unavailable comparisons never pass.

| Rung | Case | VCO1 gap | VCO2 gap | Filter gap | Largest time gap | Largest harmonic gap | Residual gap | Guard |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | plain | — | — | — | — | — | — | Fail |
| L0 | single-vco | — | — | — | — | — | — | Fail |
| L0 | bright | — | — | — | — | — | — | Fail |
| L0 | self-oscillating | -29.106 | 1281.794 | -38.958 | — | 0.009958 | -12.751 | Fail |
| L1 | plain | — | — | — | — | — | — | Fail |
| L1 | single-vco | — | — | — | — | — | — | Fail |
| L1 | bright | — | — | — | — | — | — | Fail |
| L1 | self-oscillating | 201.410 | 2229.732 | -35.953 | — | -0.036046 | -4.251 | Fail |
| L3 | plain | — | — | — | — | — | — | Pass |
| L3 | single-vco | — | — | — | — | — | — | Pass |
| L3 | bright | — | — | — | — | — | — | Fail |
| L3 | self-oscillating | 32.823 | 33.067 | -27.246 | — | -0.034307 | -2.854 | Pass |
| L3h | plain | — | — | — | — | — | — | Fail |
| L3h | single-vco | — | — | — | — | — | — | Pass |
| L3h | bright | — | — | — | — | — | — | Pass |
| L3h | self-oscillating | — | — | — | — | — | — | Fail |
| L3q | plain | — | — | — | — | — | — | Fail |
| L3q | single-vco | — | — | — | — | — | — | Fail |
| L3q | bright | — | — | — | — | — | — | Pass |
| L3q | self-oscillating | -38.546 | -37.737 | -51.591 | — | -0.025050 | -5.186 | Pass |
| L5 | plain | — | — | — | — | — | — | Fail |
| L5 | single-vco | — | — | — | — | — | — | Pass |
| L5 | bright | — | — | — | — | — | — | Fail |
| L5 | self-oscillating | — | — | — | — | — | — | Fail |

## single-vco: ten absolute harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -94.085091 | -99.954941 | -104.056089 | -106.929846 | -108.603593 | -110.410750 | -112.628994 | -114.068997 | -114.891771 | -116.426468 |
| L1 | -94.083089 | -99.956075 | -104.061995 | -106.925176 | -108.594312 | -110.417700 | -112.636806 | -114.045340 | -114.874096 | -116.438916 |
| L3 | -94.010427 | -100.083971 | -104.265315 | -106.567043 | -108.539558 | -110.999597 | -112.369369 | -113.504420 | -115.543836 | -116.674289 |
| L3h | -94.012948 | -100.076819 | -104.262301 | -106.584004 | -108.527881 | -110.984984 | -112.404012 | -113.493619 | -115.509161 | -116.728434 |
| L3q | — | — | — | — | — | — | — | — | — | — |
| L3e | — | — | — | — | — | — | — | — | — | — |
| L5 | -32.267447 | -38.835819 | -42.615091 | -45.366420 | -47.588168 | -49.498522 | -51.201421 | -52.756595 | -54.205044 | -55.570430 |

The completed single-VCO candidates have first harmonics near -94 dB re 1 V. The completed informational L5 run has -32.267447 dB re 1 V. This large difference is retained as a gap; the collapsed L3e baseline prevents target comparisons. No additional experiment investigates its cause.

## single-vco: ten harmonic errors against L3e, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | — | — | — | — | — | — | — | — | — | — |
| L1 | — | — | — | — | — | — | — | — | — | — |
| L3 | — | — | — | — | — | — | — | — | — | — |
| L3h | — | — | — | — | — | — | — | — | — | — |
| L3q | — | — | — | — | — | — | — | — | — | — |
| L3e | — | — | — | — | — | — | — | — | — | — |
| L5 | — | — | — | — | — | — | — | — | — | — |

## self-oscillating: ten absolute harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -3.240447 | -28.360451 | -20.408564 | -35.706621 | -32.624173 | -42.631945 | -42.704976 | -49.594529 | -50.819431 | -56.003013 |
| L1 | -3.240527 | -28.409894 | -20.395494 | -35.726118 | -32.597748 | -42.690677 | -42.664616 | -49.642394 | -50.677590 | -55.985134 |
| L3 | -3.239703 | -28.403981 | -20.402373 | -35.756216 | -32.593310 | -42.701775 | -42.630893 | -49.644625 | -50.737939 | -56.006429 |
| L3h | — | — | — | — | — | — | — | — | — | — |
| L3q | -3.240283 | -28.349088 | -20.397637 | -35.706646 | -32.609859 | -42.629914 | -42.626671 | -49.610142 | -50.774145 | -55.955324 |
| L3e | -3.239792 | -28.345940 | -20.403426 | -35.701790 | -32.603485 | -42.636082 | -42.650112 | -49.610976 | -50.709473 | -56.030274 |
| L5 | — | — | — | — | — | — | — | — | — | — |

## self-oscillating: ten harmonic errors against L3e, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | 0.000655 | 0.014512 | 0.005138 | 0.004831 | 0.020689 | 0.004137 | 0.054864 | 0.016446 | 0.109958 | 0.027260 |
| L1 | 0.000735 | 0.063954 | 0.007932 | 0.024328 | 0.005736 | 0.054595 | 0.014505 | 0.031418 | 0.031883 | 0.045140 |
| L3 | 0.000089 | 0.058041 | 0.001053 | 0.054426 | 0.010174 | 0.065693 | 0.019219 | 0.033649 | 0.028465 | 0.023845 |
| L3h | — | — | — | — | — | — | — | — | — | — |
| L3q | 0.000491 | 0.003148 | 0.005790 | 0.004856 | 0.006375 | 0.006168 | 0.023441 | 0.000833 | 0.064672 | 0.074950 |
| L3e | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| L5 | — | — | — | — | — | — | — | — | — | — |

## Collapses

| Rung | Case | Log time ms | Element | Attempted step s | Last saved time ms |
| --- | --- | --- | --- | --- | --- |
| L3 | bright | 50.600600000 | j2sk30ao-instance j_vco1_q5 | 2.500000000000e-18 | 50.600603172 |
| L3h | plain | 220.553000000 | j2sk30agr-instance j_keyboard_j23 | 1.250000000000e-18 | 220.552748688 |
| L3h | self-oscillating | 118.675000000 | j2sk30ao-instance j_vco1_q5 | 1.250000000000e-18 | 118.675093236 |
| L3q | plain | 230.292000000 | j2sk30ao-instance j_vco1_q5 | 6.250000000000e-19 | 230.291541703 |
| L3q | single-vco | 0.578084000 | j2sk30ao-instance j_vco1_q5 | 6.250000000000e-19 | 0.578083831 |
| L3e | plain | 55.503700000 | j2sk30ao-instance j_vco1_q5 | 3.125000000000e-19 | 55.503717769 |
| L3e | single-vco | 0.578105000 | j2sk30ao-instance j_vco1_q5 | 3.125000000000e-19 | 0.578104908 |
| L3e | bright | 205.403000000 | j2sk30ao-instance j_vco1_q5 | 3.125000000000e-19 | 205.403325999 |
| L5 | plain | 5.724810000 | j2sk30agr-instance j_vco2_q12 | 6.250000000000e-19 | 5.724808745 |
| L5 | bright | 8.147510000 | j2sk30ao-instance j_vco1_q5 | 6.250000000000e-19 | 8.147506423 |
| L5 | self-oscillating | 30.386600000 | j2sk30agr-instance j_vco1_q1 | 6.250000000000e-19 | 30.386606000 |

## Choice, half-step proof and preview

No independent candidate meets every target and start guard against L3e; report measured gaps for the lead.

```json
{
  "eligible_candidates": [],
  "proofs": {}
}
```

Both lab selections, `REFERENCE_OPTIONS` (ReferenceOptions) and `PREVIEW_OPTIONS` (PreviewOptions), are unset. `note` and `note-preview` refuse an unproved default before creating output. Explicit solver settings remain available to the bounded measurement API.

## Excluded fixture attempts

Six earlier self-oscillating fixture attempts are excluded: [three with high-pass cutoff 0](../work/convergence-2-study/excluded-open-high-pass/README.md), and [three with the correct filter settings but the remaining plain panel](../work/convergence-2-study/excluded-default-panel/README.md). Four completed or collapsed and two were deliberately cancelled by verified exact PID. Their child cost is 567.349 CPU s, separately from the 28 requested runs. A false spectral period on a non-oscillating drift prompted the native-cycle guard. No excluded measure qualifies a setting. The identical decks for the other cases were reused; their original evaluations remain beside the final reanalysis.

## Reproduction and validation

Build offline in this worktree with `CARGO_TARGET_DIR="$PWD/target/convergence-2" CARGO_BUILD_JOBS=4 ionice -c3 cargo build --offline -p ms20-lab --bin ms20-lab`. Run `ionice -c3 target/convergence-2/debug/ms20-lab convergence <absolute-output-directory>`. The existing output directory is reused only when machine, simulator, setup, solver, duration and the complete deck match. The simulator belongs to the kit; the accounting wrapper adds the CPU limit and child accounting. No ngspice executable is launched directly.

[The run records](../work/convergence-2-study/README.md) retain exact decks, logs, settings, evaluations, child accounting and [the study metadata](../work/convergence-2-study/study.json). Native rawfiles stay local and ignored. `summarise.py` regenerates this document without simulations. The first study below is preserved from commit `1db0644`.

The named tests `generator_crossings_measure_signed_dc_offset_envelopes_and_reject_invalid_data`, `comparisons_enforce_node_times_audio_and_pitch_targets_independently`, `convergence_measurements_reject_nan_short_missing_and_invalid_inputs`, `choice_excludes_baseline_self_comparison_and_requires_every_case_guard`, `filter_period_requires_twenty_native_cycles_and_rejects_drift_nan_short_and_missing_data`, `note_defaults_require_proved_reference_and_preview_choices_before_creating_output`, and the retained collapse and accounting tests enforce the measurements and fail-closed selection. [Required debug checks](../work/convergence-2-study/checks.md) record the final validation.

## History: the first study (D33 and D34)

### Convergence study: no setting meets the D33 targets

No independent candidate meets every target and start guard against L3q.
All thirty planned case/rung combinations are recorded: seventeen complete
300 ms and thirteen collapse. Twenty-three runs are new and seven are reused
from the identical D32 decks. No run reaches its 1200 CPU s limit.
The new runs cost 3405.904460 analysis CPU s; the retained runs cost
1899.169880 CPU s, for 5305.074340 CPU s across the table.

Under D33, this is the stop for the lead's decision. No reference or preview
constant is approved, no eligible choice reaches a half-step proof, and no
trapezoidal cross-check is run. The lab's note defaults remain provisional.
L3q's self-comparisons are not evidence of convergence. All costs, rejected
fractions, independent measures, target gaps, ten harmonic levels and errors,
start guards and collapses follow. The [run records](../work/convergence-d33-study/README.md)
hold the exact decks, logs and metadata; rawfiles remain local.

All runs use the unchanged D32 cards and the same thirteen connected sections,
ideal rails, default trims and three panels. Each requests 300 ms under a
1200 CPU s limit on omarchy, with ngspice 47, nice 19 and ionice class 3.
The kit's four shared simulator slots and timing lock apply. The three cases
of a rung may run together; all finish before the next rung begins.
Exact decks, logs, settings and step summaries are retained. Native rawfiles
remain local and ignored. Reused runs retain their original cost and metadata.
Rejected fraction means rejected / (accepted + rejected); missing final
accounting after a CPU limit is unavailable, never inferred as zero.

A collapse is a rung result under D33. Its exact log, element, time, attempted
and saved steps, cost and counters are recorded and excluded from selection.
The strict note gate still rejects it. For a collapse after a completed operating point, the study classifier
removes exactly one collapse line and its abort before validating other lines.
The initial-timepoint form records the exact failed homotopy, zero data rows,
abort and resulting unavailable-vector/write diagnostics as a failed rung.
It requires zero accepted points, iterations and transient timepoints, positive
integer rejected points and no rawfile. Its rejected fraction is 100 percent,
with no saved or attempted step claimed. Every additional diagnostic or NaN
is rejected. The note gate accepts neither form.
No circuit remedy, altered start, part, card or trim is tried.

The previous key is held from 0 to 20 ms and released over 10 us. The new key
presses at 70.014 ms and releases from 190.014 to 190.024 ms. Every eligible
run must have finite full coverage, a measured hold voltage at 20 ms, both
VCOs steady and both envelopes confirmed released before the new key.
Plain keeps the default panel. Bright uses both highest ranges, sawtooth and
open filters. Driven low-pass uses VCO1 sawtooth at level 10, VCO2 at 0,
low-pass cutoff 5 and peak 10, and the high-pass open.
Self-oscillation remains **pending factory 7-4 calibration of VR8**. This
study does not investigate that circuit question.

#### Measurements

VCO periods use native rising midrange crossings over 130.014 to 185.014 ms.
Audio uses the common 768 kHz interpolation, 513-tap Blackman low-pass at
44 kHz and 96 kHz samples. The driven output period is the strongest spectral
line from 40 to 5000 Hz over that steady window, with a Blackman window and
continuous peak interpolation. Two centred one-driving-period mean
subtractions remove slow DC drift only in the detector. Its frequency ratio
to VCO1 is reported independently; the drive never substitutes for the output
period. The retained driven traces' strongest line is near 806 Hz, about
1.46 times VCO1, explaining why the old VCO-constrained cycle detector failed.
The synthetic resonant-line test measures a known 805.271 Hz output with a
551.731 Hz drive, harmonics and DC drift, within 5 ppm.

Output envelope attack is the 10-to-90-percent rise, decay the interval from
peak to within 10 percent of sustain, and release the 90-to-10-percent fall,
using centred one-primary-period RMS with local mean removed. A separate decay
resolved by neither run is not applicable; mismatched resolution fails.
Twenty primary periods and an 8192-point phase grid give the ten absolute
harmonic levels in dB re 1 V without level normalization. The primary is VCO1
for plain and bright and the output's spectral period for driven low-pass.
Residual alignment uses that primary period and one constant phase offset
over 130.014 to 185.014 ms. Window DC is removed, amplitude retained, and the
other oscillator is not separately warped.

Targets are 10 ppm for each VCO period and the driven output period,
0.1 percent for envelope times, 0.1 dB for each harmonic and at most -70 dB
for residual. Preview requires at most -40 dB plus every start guard.
L3q is the comparison baseline. L0 through L3h are independent candidates;
L3q's self-comparison cannot select a reference. L4 through L7 are information.
The chosen candidate must pass the same targets at half its maximum step.
L3h is L3's half step; L3q is L3h's half step.

The record contains 30 attempted runs, including 7 reused runs and 23 new runs.

#### Rungs

| Rung | reltol | trtol | Maximum step, us | Role |
| --- | --- | --- | --- | --- |
| L0 | 0.001 | 7 | 4.000 | Candidate |
| L1 | 0.001 | 7 | 2.000 | Candidate |
| L2 | 0.0001 | 7 | 2.000 | Candidate |
| L3 | 0.0001 | 1 | 2.000 | Candidate |
| L3h | 0.0001 | 1 | 1.000 | Candidate |
| L3q | 0.0001 | 1 | 0.500 | Baseline |
| L4 | 1e-05 | 1 | 2.000 | Information |
| L5 | 1e-05 | 1 | 1.000 | Information |
| L6 | 1e-06 | 1 | 1.000 | Information |
| L7 | 1e-06 | 1 | 0.500 | Information |

#### Every run

| Rung | Case | Outcome | Analysis CPU s | Accepted | Rejected | Rejected fraction % | Minimum saved step, ps | Completed operating-point stage |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | Complete | 96.927100 | 160487 | 38128 | 19.197 | 1.890488 | dynamic gmin stepping |
| L0 | Bright | Complete | 185.040000 | 216894 | 57440 | 20.938 | 21.026181 | dynamic gmin stepping |
| L0 | Driven low-pass | Complete | 91.929500 | 152822 | 34508 | 18.421 | 8.475803 | dynamic gmin stepping |
| L1 | Plain | Complete | 108.474000 | 229031 | 35620 | 13.459 | 6.721651 | dynamic gmin stepping |
| L1 | Bright | Complete | 195.613000 | 283551 | 54830 | 16.204 | 5.486722 | dynamic gmin stepping |
| L1 | Driven low-pass | Complete | 101.844000 | 215579 | 30318 | 12.330 | 8.522516 | dynamic gmin stepping |
| L2 | Plain | Complete | 214.000000 | 455216 | 89268 | 16.395 | 0.008799 | dynamic gmin stepping |
| L2 | Bright | Complete | 442.370000 | 808963 | 197124 | 19.593 | 4.585859 | transient operating-point fallback |
| L2 | Driven low-pass | Complete | 186.935000 | 450221 | 87484 | 16.270 | 0.875550 | dynamic gmin stepping |
| L3 | Plain | Complete | 251.879000 | 617882 | 114272 | 15.608 | 0.007189 | dynamic gmin stepping |
| L3 | Bright | Complete | 593.265000 | 1383451 | 290917 | 17.375 | 0.791839 | transient operating-point fallback |
| L3 | Driven low-pass | Complete | 208.914000 | 609461 | 110073 | 15.298 | 0.089335 | dynamic gmin stepping |
| L3h | Plain | Collapse | 342.371000 | 866680 | 134363 | 13.422 | 0.008382 | dynamic gmin stepping |
| L3h | Bright | Complete | 636.363000 | 1495851 | 282400 | 15.881 | 1.239564 | transient operating-point fallback |
| L3h | Driven low-pass | Complete | 241.779000 | 751768 | 107654 | 12.526 | 0.021469 | dynamic gmin stepping |
| L3q | Plain | Complete | 395.587000 | 1114548 | 123624 | 9.984 | 0.004913 | dynamic gmin stepping |
| L3q | Bright | Complete | 683.197000 | 1743074 | 270149 | 13.419 | 0.276073 | transient operating-point fallback |
| L3q | Driven low-pass | Complete | 304.032000 | 1031678 | 103246 | 9.097 | 0.011102 | dynamic gmin stepping |
| L4 | Plain | Collapse | 1.806880 | 2099 | 567 | 21.268 | 0.232357 | transient operating-point fallback |
| L4 | Bright | Collapse | 1.830130 | 2101 | 565 | 21.193 | 0.409628 | transient operating-point fallback |
| L4 | Driven low-pass | Collapse | 1.728140 | 2028 | 563 | 21.729 | 0.225285 | transient operating-point fallback |
| L5 | Plain | Collapse | 2.092650 | 3238 | 553 | 14.587 | 0.897157 | transient operating-point fallback |
| L5 | Bright | Collapse | 2.127590 | 3246 | 564 | 14.803 | 0.123267 | transient operating-point fallback |
| L5 | Driven low-pass | Collapse | 2.000330 | 3171 | 543 | 14.620 | 0.224674 | transient operating-point fallback |
| L6 | Plain | Collapse | 2.012790 | 3669 | 446 | 10.838 | 0.004534 | dynamic gmin stepping |
| L6 | Bright | Collapse | 0.560325 | 0 | 10 | 100.000 | — | failed transient operating-point fallback |
| L6 | Driven low-pass | Collapse | 4.203510 | 11464 | 941 | 7.586 | 0.023915 | dynamic gmin stepping |
| L7 | Plain | Collapse | 3.068170 | 3987 | 480 | 10.745 | 0.017182 | dynamic gmin stepping |
| L7 | Bright | Collapse | 0.551735 | 0 | 10 | 100.000 | — | failed transient operating-point fallback |
| L7 | Driven low-pass | Collapse | 2.572490 | 5587 | 656 | 10.508 | 0.067526 | dynamic gmin stepping |

#### Start guards

Times are absolute ms; envelopes include their 10 ms confirmation.

| Rung | Case | C6 at 20 ms, V | VCO1 steady, ms | VCO2 steady, ms | EG1 released, ms | EG2 released, ms | Guard |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | 4.193254589328 | 38.407084 | 39.769883 | 62.722969 | 50.411349 | Pass |
| L0 | Bright | 4.193254589328 | — | — | — | — | vco2_ramp is not steady over ten cycles: mean-period spread 0.0009663354082904974, cycle-to-cycle change 0.0013078301371418632 |
| L0 | Driven low-pass | 4.193254589328 | 39.130253 | 39.836487 | 62.726061 | 50.410949 | Pass |
| L1 | Plain | 4.193254589329 | 38.437875 | 39.210463 | 62.723310 | 50.408865 | Pass |
| L1 | Bright | 4.193254589329 | 29.664614 | 24.719194 | 62.723261 | 50.408530 | Pass |
| L1 | Driven low-pass | 4.193254589329 | 39.750577 | 39.801311 | 62.727771 | 50.408473 | Pass |
| L2 | Plain | 4.193254589329 | 38.363882 | 39.701256 | 62.719476 | 50.408552 | Pass |
| L2 | Bright | 4.193254360736 | 29.115911 | 24.589558 | 62.021243 | 49.791406 | Pass |
| L2 | Driven low-pass | 4.193254589329 | 38.361346 | 39.699356 | 62.720030 | 50.408868 | Pass |
| L3 | Plain | 4.193254589329 | 39.681872 | 39.704389 | 62.726737 | 50.408602 | Pass |
| L3 | Bright | 4.193254360736 | 29.119265 | 24.591841 | 62.020689 | 49.792815 | Pass |
| L3 | Driven low-pass | 4.193254589329 | 39.679925 | 39.702427 | 62.727373 | 50.408969 | Pass |
| L3h | Plain | 4.193254589329 | 38.615298 | 39.954132 | 62.724972 | 50.409006 | Collapsed; not eligible |
| L3h | Bright | 4.193254360733 | 29.119974 | 24.592075 | 62.020674 | 49.792565 | Pass |
| L3h | Driven low-pass | 4.193254589329 | 39.929593 | 39.955687 | 62.728559 | 50.408703 | Pass |
| L3q | Plain | 4.193254589328 | 38.572574 | 38.359883 | 62.720399 | 50.409042 | Pass |
| L3q | Bright | 4.193254360732 | 29.120683 | 24.592480 | 62.020202 | 49.792080 | Pass |
| L3q | Driven low-pass | 4.193254589328 | 39.887161 | 38.359799 | 62.723048 | 50.408667 | Pass |
| L4 | Plain | — | — | — | — | — | Collapsed; not eligible |
| L4 | Bright | — | — | — | — | — | Collapsed; not eligible |
| L4 | Driven low-pass | — | — | — | — | — | Collapsed; not eligible |
| L5 | Plain | — | — | — | — | — | Collapsed; not eligible |
| L5 | Bright | — | — | — | — | — | Collapsed; not eligible |
| L5 | Driven low-pass | — | — | — | — | — | Collapsed; not eligible |
| L6 | Plain | — | — | — | — | — | Collapsed; not eligible |
| L6 | Bright | — | — | — | — | — | Collapsed; not eligible |
| L6 | Driven low-pass | — | — | — | — | — | Collapsed; not eligible |
| L7 | Plain | — | — | — | — | — | Collapsed; not eligible |
| L7 | Bright | — | — | — | — | — | Collapsed; not eligible |
| L7 | Driven low-pass | — | — | — | — | — | Collapsed; not eligible |

#### Absolute measures

| Rung | Case | VCO1 period, ms | VCO2 period, ms | Output period, ms | Output Hz | Output Hz / VCO1 Hz | Attack, ms | Decay, ms | Release, ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | 1.811499941 | 1.814020249 | — | — | — | 4.250158233 | 47.248690224 | 2.125414110 |
| L0 | Bright | 0.907382127 | 0.454581078 | — | — | — | 4.635837282 | 47.331823424 | 1.256000237 |
| L0 | Driven low-pass | 1.811594321 | 1.814105367 | 1.240084024 | 806.396970 | 1.460864 | 4.634694784 | 41.011693746 | 12.230796209 |
| L1 | Plain | 1.811962441 | 1.814489236 | — | — | — | 4.309114427 | 46.553843288 | 2.055677826 |
| L1 | Bright | 0.907573558 | 0.454700504 | — | — | — | 4.657774462 | 47.015012673 | 1.153765060 |
| L1 | Driven low-pass | 1.811989912 | 1.814497795 | 1.239153977 | 807.002212 | 1.462280 | 5.045632474 | 41.471942456 | 12.276585686 |
| L2 | Plain | 1.812122805 | 1.813399182 | — | — | — | 4.256656784 | 47.198631190 | 2.088544922 |
| L2 | Bright | 0.907793983 | 0.454565893 | — | — | — | 0.947966687 | 3.270470781 | 64.231570429 |
| L2 | Driven low-pass | 1.812124331 | 1.813416409 | 1.240666122 | 806.018624 | 1.460606 | 6.449396422 | 33.242689094 | 9.322668003 |
| L3 | Plain | 1.812356478 | 1.813476478 | — | — | — | 4.398672335 | 47.036006933 | 2.160332652 |
| L3 | Bright | 0.907984286 | 0.454660275 | — | — | — | 0.948422474 | 3.266657294 | 63.204747838 |
| L3 | Driven low-pass | 1.812354933 | 1.813470482 | 1.239225419 | 806.955687 | 1.462490 | 5.026439052 | 41.512278836 | 11.834835591 |
| L3h | Bright | 0.908020262 | 0.454667711 | — | — | — | 0.948415865 | 3.267236292 | 63.128773033 |
| L3h | Driven low-pass | 1.812429356 | 1.813544124 | 1.239107721 | 807.032337 | 1.462689 | 7.073159485 | 37.780179996 | 1.212654286 |
| L3q | Plain | 1.812513815 | 1.813607371 | — | — | — | 5.024531879 | 46.713969878 | 1.974043443 |
| L3q | Bright | 0.908059285 | 0.454685347 | — | — | — | 0.948496969 | 3.268513963 | 62.994392830 |
| L3q | Driven low-pass | 1.812488305 | 1.813603679 | 1.239048214 | 807.071096 | 1.462807 | 6.995401319 | 37.782321158 | 1.201840381 |

#### Every measure against L3q

| Rung | Case | VCO1 ppm | VCO2 ppm | Output ppm | Attack % | Decay % | Release % | Largest harmonic error dB | Residual dB | Targets and guard |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | 559.375 | 227.656 | — | 15.4119 | 1.1447 | 7.6681 | 1.479348 | -18.115 | Miss |
| L0 | Bright | 745.720 | 229.322 | — | 388.7562 | 1348.1145 | 98.0062 | 67.899559 | 29.492 | Miss |
| L0 | Driven low-pass | 493.236 | 276.625 | 835.973 | 33.7465 | 8.5473 | 917.6723 | 11.828753 | -6.978 | Miss |
| L1 | Plain | 304.204 | 486.249 | — | 14.2385 | 0.3428 | 4.1354 | 10.963345 | -6.250 | Miss |
| L1 | Bright | 534.907 | 33.334 | — | 391.0690 | 1338.4217 | 98.1685 | 68.428483 | 29.479 | Miss |
| L1 | Driven low-pass | 274.977 | 493.005 | 85.358 | 27.8722 | 9.7655 | 921.4822 | 17.447291 | -1.960 | Miss |
| L2 | Plain | 215.728 | 114.793 | — | 15.2825 | 1.0375 | 5.8004 | 1.676681 | -17.808 | Miss |
| L2 | Bright | 292.164 | 262.718 | — | 0.0559 | 0.0599 | 1.9639 | 9.288945 | -57.426 | Miss |
| L2 | Driven low-pass | 200.815 | 103.259 | 1305.767 | 7.8052 | 12.0152 | 675.6993 | 13.963251 | -4.191 | Miss |
| L3 | Plain | 86.806 | 72.172 | — | 12.4561 | 0.6894 | 9.4369 | 2.435166 | -20.879 | Miss |
| L3 | Bright | 82.592 | 55.141 | — | 0.0079 | 0.0568 | 0.3339 | 0.990009 | -66.130 | Miss |
| L3 | Driven low-pass | 73.585 | 73.443 | 143.017 | 28.1465 | 9.8722 | 884.7261 | 17.162440 | -2.129 | Miss |
| L3h | Plain | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.29758, timestep = 1.25e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L3h | Bright | 42.974 | 38.789 | — | 0.0086 | 0.0391 | 0.2133 | 0.450943 | -73.751 | Miss |
| L3h | Driven low-pass | 32.524 | 32.838 | 48.026 | 1.1116 | 0.0057 | 0.8998 | 15.978183 | -33.318 | Miss |
| L3q | Plain | 0.000 | 0.000 | — | 0.0000 | 0.0000 | 0.0000 | 0.000000 | -205.148 | Self; baseline only |
| L3q | Bright | 0.000 | 0.000 | — | 0.0000 | 0.0000 | 0.0000 | 0.000000 | -233.449 | Self; baseline only |
| L3q | Driven low-pass | 0.000 | 0.000 | 0.000 | 0.0000 | 0.0000 | 0.0000 | 0.000000 | -211.577 | Self; baseline only |
| L4 | Plain | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L4 | Bright | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L4 | Driven low-pass | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.00242677, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L5 | Plain | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 1.25e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L5 | Bright | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 1.25e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L5 | Driven low-pass | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.00242677, timestep = 1.25e-18: trouble with j2sk30agr-instance j_keyboard_j23 |
| L6 | Plain | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 5.27235e-05, timestep = 1.25e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L6 | Bright | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; initial timepoint: trouble with j2sk30ao-instance j_mg_q17 |
| L6 | Driven low-pass | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.00096848, timestep = 1.25e-18: trouble with j2sk30ao-instance j_vco1_q5 |
| L7 | Plain | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000273823, timestep = 6.25e-19: trouble with j2sk30ao-instance j_vco2_q8 |
| L7 | Bright | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; initial timepoint: trouble with j2sk30ao-instance j_mg_q17 |
| L7 | Driven low-pass | — | — | — | — | — | — | — | — | candidate measure unavailable: doAnalyses: TRAN:  Timestep too small; time = 0.000267524, timestep = 6.25e-19: trouble with j2sk30ao-instance j_vco1_q5 |

#### Gaps against the targets

Positive values exceed the target; negative values are margin within it. Period gaps are ppm, envelope gaps are percentage points, harmonic and residual gaps are dB. Unavailable measures never pass.

| Rung | Case | VCO1 gap | VCO2 gap | Output gap | Attack gap | Decay gap | Release gap | Largest harmonic gap | Residual gap | Envelope resolution |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | 549.375 | 217.656 | — | 15.3119 | 1.0447 | 7.5681 | 1.379348 | 51.885 | Same |
| L0 | Bright | 735.720 | 219.322 | — | 388.6562 | 1348.0145 | 97.9062 | 67.799559 | 99.492 | Same |
| L0 | Driven low-pass | 483.236 | 266.625 | 825.973 | 33.6465 | 8.4473 | 917.5723 | 11.728753 | 63.022 | Same |
| L1 | Plain | 294.204 | 476.249 | — | 14.1385 | 0.2428 | 4.0354 | 10.863345 | 63.750 | Same |
| L1 | Bright | 524.907 | 23.334 | — | 390.9690 | 1338.3217 | 98.0685 | 68.328483 | 99.479 | Same |
| L1 | Driven low-pass | 264.977 | 483.005 | 75.358 | 27.7722 | 9.6655 | 921.3822 | 17.347291 | 68.040 | Same |
| L2 | Plain | 205.728 | 104.793 | — | 15.1825 | 0.9375 | 5.7004 | 1.576681 | 52.192 | Same |
| L2 | Bright | 282.164 | 252.718 | — | -0.0441 | -0.0401 | 1.8639 | 9.188945 | 12.574 | Same |
| L2 | Driven low-pass | 190.815 | 93.259 | 1295.767 | 7.7052 | 11.9152 | 675.5993 | 13.863251 | 65.809 | Same |
| L3 | Plain | 76.806 | 62.172 | — | 12.3561 | 0.5894 | 9.3369 | 2.335166 | 49.121 | Same |
| L3 | Bright | 72.592 | 45.141 | — | -0.0921 | -0.0432 | 0.2339 | 0.890009 | 3.870 | Same |
| L3 | Driven low-pass | 63.585 | 63.443 | 133.017 | 28.0465 | 9.7722 | 884.6261 | 17.062440 | 67.871 | Same |
| L3h | Plain | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L3h | Bright | 32.974 | 28.789 | — | -0.0914 | -0.0609 | 0.1133 | 0.350943 | -3.751 | Same |
| L3h | Driven low-pass | 22.524 | 22.838 | 38.026 | 1.0116 | -0.0943 | 0.7998 | 15.878183 | 36.682 | Same |
| L3q | Plain | -10.000 | -10.000 | — | -0.1000 | -0.1000 | -0.1000 | -0.100000 | -135.148 | Same |
| L3q | Bright | -10.000 | -10.000 | — | -0.1000 | -0.1000 | -0.1000 | -0.100000 | -163.449 | Same |
| L3q | Driven low-pass | -10.000 | -10.000 | -10.000 | -0.1000 | -0.1000 | -0.1000 | -0.100000 | -141.577 | Same |
| L4 | Plain | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L4 | Bright | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L4 | Driven low-pass | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L5 | Plain | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L5 | Bright | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L5 | Driven low-pass | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L6 | Plain | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L6 | Bright | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L6 | Driven low-pass | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L7 | Plain | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L7 | Bright | — | — | — | — | — | — | — | — | Unavailable; excluded |
| L7 | Driven low-pass | — | — | — | — | — | — | — | — | Unavailable; excluded |

#### Plain: all ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -39.780243 | -51.587216 | -54.396348 | -56.416931 | -57.550574 | -59.428525 | -61.880681 | -64.194802 | -66.192081 | -67.259452 |
| L1 | -43.929891 | -45.125938 | -64.450889 | -52.184781 | -66.248111 | -56.293350 | -69.415728 | -59.598744 | -71.622951 | -62.466795 |
| L2 | -40.034265 | -51.608947 | -53.364168 | -54.955793 | -57.300467 | -60.674501 | -62.944036 | -62.874741 | -63.266959 | -65.111031 |
| L3 | -39.697285 | -51.327812 | -53.325370 | -56.741143 | -59.476450 | -61.223374 | -63.330029 | -65.568315 | -67.258375 | -68.176887 |
| L3q | -39.669633 | -51.417387 | -53.487544 | -56.399768 | -58.977148 | -60.717402 | -62.380906 | -63.631584 | -64.823209 | -65.780104 |

#### Plain: all ten harmonic errors against L3q, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | 0.110610 | 0.169829 | 0.908805 | 0.017163 | 1.426575 | 1.288877 | 0.500225 | 0.563218 | 1.368872 | 1.479348 |
| L1 | 4.260258 | 6.291449 | 10.963345 | 4.214987 | 7.270963 | 4.424052 | 7.034821 | 4.032840 | 6.799742 | 3.313309 |
| L2 | 0.364632 | 0.191560 | 0.123376 | 1.443975 | 1.676681 | 0.042902 | 0.563130 | 0.756843 | 1.556250 | 0.669073 |
| L3 | 0.027652 | 0.089575 | 0.162174 | 0.341375 | 0.499302 | 0.505971 | 0.949122 | 1.936731 | 2.435166 | 2.396783 |
| L3q | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |

#### Bright: all ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -51.099918 | -40.325925 | -54.979554 | -48.115044 | -63.890486 | -54.555942 | -67.708229 | -61.073590 | -76.041316 | -62.020355 |
| L1 | -51.081950 | -40.404538 | -54.450630 | -48.007926 | -63.760671 | -54.816900 | -68.912947 | -60.707746 | -73.376017 | -62.041881 |
| L2 | -113.450850 | -103.558984 | -120.682236 | -108.141451 | -123.504403 | -112.785752 | -128.535182 | -120.014374 | -140.904900 | -121.541160 |
| L3 | -114.034538 | -103.364112 | -122.206994 | -108.070061 | -124.131162 | -113.347204 | -127.399938 | -120.826994 | -132.605964 | -120.582840 |
| L3h | -114.124795 | -103.317728 | -122.514538 | -108.135749 | -124.379711 | -113.306406 | -127.400505 | -120.902334 | -132.066898 | -120.432713 |
| L3q | -114.227285 | -103.280809 | -122.879113 | -108.150533 | -124.677416 | -113.449653 | -127.542599 | -120.782703 | -131.615955 | -120.155277 |

#### Bright: all ten harmonic errors against L3q, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | 63.127367 | 62.954884 | 67.899559 | 60.035489 | 60.786929 | 58.893711 | 59.834370 | 59.709113 | 55.574639 | 58.134922 |
| L1 | 63.145336 | 62.876271 | 68.428483 | 60.142607 | 60.916744 | 58.632753 | 58.629652 | 60.074957 | 58.239938 | 58.113397 |
| L2 | 0.776435 | 0.278175 | 2.196877 | 0.009082 | 1.173012 | 0.663900 | 0.992583 | 0.768328 | 9.288945 | 1.385883 |
| L3 | 0.192747 | 0.083303 | 0.672119 | 0.080472 | 0.546254 | 0.102448 | 0.142661 | 0.044292 | 0.990009 | 0.427562 |
| L3h | 0.102490 | 0.036919 | 0.364575 | 0.014784 | 0.297705 | 0.143246 | 0.142094 | 0.119631 | 0.450943 | 0.277435 |
| L3q | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |

#### Driven low-pass: all ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -39.177903 | -66.906472 | -68.840017 | -78.678449 | -78.251778 | -81.040745 | -89.644309 | -89.616170 | -87.670801 | -93.734868 |
| L1 | -38.963849 | -62.890460 | -70.327489 | -78.521815 | -76.284729 | -84.291844 | -95.965555 | -83.997631 | -90.106432 | -94.079364 |
| L2 | -38.986258 | -71.121247 | -70.410531 | -74.526525 | -78.817404 | -82.574207 | -85.914419 | -89.366136 | -90.663702 | -92.320430 |
| L3 | -39.024300 | -62.760068 | -69.722515 | -84.918825 | -81.316302 | -80.838319 | -82.715230 | -91.248016 | -94.762981 | -89.913061 |
| L3h | -39.156516 | -67.582999 | -68.891400 | -79.798673 | -79.340987 | -80.954748 | -84.867925 | -85.466739 | -87.241769 | -88.753993 |
| L3q | -39.163467 | -68.292932 | -70.184950 | -79.337438 | -81.348548 | -87.437531 | -99.877670 | -101.444922 | -95.697059 | -94.367003 |

#### Driven low-pass: all ten harmonic errors against L3q, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | 0.014435 | 1.386460 | 1.344933 | 0.658989 | 3.096770 | 6.396786 | 10.233361 | 11.828753 | 8.026258 | 0.632135 |
| L1 | 0.199618 | 5.402472 | 0.142539 | 0.815622 | 5.063820 | 3.145687 | 3.912115 | 17.447291 | 5.590628 | 0.287639 |
| L2 | 0.177209 | 2.828316 | 0.225582 | 4.810913 | 2.531144 | 4.863324 | 13.963251 | 12.078787 | 5.033357 | 2.046573 |
| L3 | 0.139167 | 5.532864 | 0.462435 | 5.581387 | 0.032247 | 6.599212 | 17.162440 | 10.196906 | 0.934078 | 4.453942 |
| L3h | 0.006951 | 0.709933 | 1.293550 | 0.461236 | 2.007562 | 6.482783 | 15.009746 | 15.978183 | 8.455290 | 5.613010 |
| L3q | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |

#### Collapses

| Rung | Case | Log time, ms | Element | Last saved time, ms | Attempted step, s |
| --- | --- | --- | --- | --- | --- |
| L3h | Plain | 297.580000000 | j2sk30ao-instance j_vco1_q5 | 297.579554881 | 0.000000000000000001250 |
| L4 | Plain | 2.426790000 | j2sk30ao-instance j_vco1_q5 | 2.426788080 | 0.000000000000000002500 |
| L4 | Bright | 2.426790000 | j2sk30ao-instance j_vco1_q5 | 2.426787762 | 0.000000000000000002500 |
| L4 | Driven low-pass | 2.426770000 | j2sk30ao-instance j_vco1_q5 | 2.426768453 | 0.000000000000000002500 |
| L5 | Plain | 2.426790000 | j2sk30ao-instance j_vco1_q5 | 2.426791213 | 0.000000000000000001250 |
| L5 | Bright | 2.426790000 | j2sk30ao-instance j_vco1_q5 | 2.426791497 | 0.000000000000000001250 |
| L5 | Driven low-pass | 2.426770000 | j2sk30agr-instance j_keyboard_j23 | 2.426771700 | 0.000000000000000001250 |
| L6 | Plain | 0.052723500 | j2sk30ao-instance j_vco1_q5 | 0.052723473 | 0.000000000000000001250 |
| L6 | Bright | Initial timepoint | j2sk30ao-instance j_mg_q17 | — | — |
| L6 | Driven low-pass | 0.968480000 | j2sk30ao-instance j_vco1_q5 | 0.968479509 | 0.000000000000000001250 |
| L7 | Plain | 0.273823000 | j2sk30ao-instance j_vco2_q8 | 0.273822987 | 0.000000000000000000625 |
| L7 | Bright | Initial timepoint | j2sk30ao-instance j_mg_q17 | — | — |
| L7 | Driven low-pass | 0.267524000 | j2sk30ao-instance j_vco1_q5 | 0.267523576 | 0.000000000000000000625 |

#### Choice and half-step proof


No reference or lab constant is proved. No independent candidate meets every target and start guard against L3q; report measured gaps for the lead.

#### Preview

No independent candidate is recorded meeting the preview residual and all start guards.

#### Trapezoidal cross-check

Not run before a reference choice is proved.

Study status: **no-choice**.

[Required debug checks](../work/convergence-d33-study/checks.md), [read-only reanalysis](../work/convergence-d33-study/reanalyse.rs), and [complete study metadata](../work/convergence-d33-study/study.json) retain the evidence.

All 107 required debug tests pass.
