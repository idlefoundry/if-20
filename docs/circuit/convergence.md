# Convergence study: stopped at L4 plain

This study uses the D32 2SK30A cards merged from main at b158e24.
Seven new bounded transients ran; no CPU limit was reached.
The planned eight-rung walk begins at L2 and would rerun L0 and L1 with
these same cards after L7. It stops at L4 plain's simulator collapse. The [previous-card study](../work/convergence-driven-study/README.md) remains historical; its results are not mixed with D32 runs.
A measure or start-guard miss disqualifies a rung and continues the ladder.
A simulator error or timestep collapse stops it. Each transient is bounded
to 1200 CPU s through the kit's shared slots and timing lock, at nice 19
and ionice class 3 on omarchy. All comparisons use ngspice 47 on this
machine. Exact decks, logs, settings and native step summaries are retained;
native rawfiles and wrappers remain locally and are ignored.
Rejected-step fraction means rejected / (accepted + rejected).

The cases each request 0.3 s, holding the previous key until 20 ms,
releasing it from 20.000 to 20.010 ms, pressing the new key at 70.014 ms
and releasing it from 190.014 to 190.024 ms. Plain uses the note's default
panel and provisional trims. Bright sets both highest ranges, both sawtooth
waveforms and open filters. Driven low-pass sets VCO1 sawtooth at level
10 (fraction 1), VCO2 at 0, low-pass cutoff 5 (0.5), peak 10 (1) and the
high-pass open (cutoff 0). D29's thirteen connected sections, all parts,
trims and rails remain unchanged; all runs use the revised D32 cards. The low-pass self-oscillation
check is pending factory 7-4 calibration of VR8, after which it will be
added as a check of the choice. This study does not investigate that question.

## Methods and targets

Native rising midrange crossings give each VCO's mean period over
130.014 to 185.014 ms. Output is interpolated at 768 kHz, filtered at
44 kHz with the existing 513-tap Blackman kernel and sampled at 96 kHz.
The driven output's independent cycle detector uses two centred one-period
moving-mean subtractions to remove slow DC drift, then a zero-phase
Blackman low-pass at 1.4 times the approximate driving frequency. Its
rising zero crossings measure the period at SIGNAL OUT. That filter is
used only for cycle detection, not for harmonics or the aligned residual.

Output envelope times use centred one-period RMS with local mean removed.
The attack is the 10-to-90-percent rise, decay is the interval from peak
to within 10 percent of sustain, and release is the 90-to-10-percent fall.
An explicitly unresolved separate decay is not applicable when both runs
resolve none. Harmonics integrate twenty primary periods on an 8192-point
phase grid, as absolute amplitudes in dB re 1 V, without level normalisation.
For plain and bright the primary period is VCO1's; for driven low-pass it
is the measured output period. The residual aligns that period and one
constant phase offset over 130.014 to 185.014 ms, using a 64-tap fractional-delay
kernel. Each window's DC is removed; amplitude is retained, and the second
VCO is not separately warped. Targets are 10 ppm for periods, 0.1 percent
for envelope times, 0.1 dB for each harmonic and at most -70 dB for residual.
Preview uses at most -40 dB and must pass every start guard in all cases.

## Ladder

| Rung | reltol | trtol | Maximum step, us | Result |
| --- | --- | --- | --- | --- |
| L0 | 0.001 | 7 | 4.000 | Planned revised-card rerun; not started after the stop. |
| L1 | 0.001 | 7 | 2.000 | Planned revised-card rerun; not started after the stop. |
| L2 | 0.0001 | 7 | 2.000 | All transients and starts pass; driven output period unresolved. |
| L3 | 0.0001 | 1 | 2.000 | All transients and starts pass; driven output period unresolved. |
| L4 | 1e-05 | 1 | 2.000 | Plain collapses at 2.42679 ms; other cases not started. |
| L5 | 1e-05 | 1 | 1.000 | Not started after the simulator stop. |
| L6 | 1e-06 | 1 | 1.000 | Not started after the simulator stop. |
| L7 | 1e-06 | 1 | 0.500 | Not started after the simulator stop. |


## Every run

| Rung | Case | Transient | Analysis CPU s | Accepted | Rejected | Rejected fraction % | Smallest saved step, ps | Completed operating-point stage |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Plain | Completes | 214.000000 | 455216 | 89268 | 16.395 | 0.009 | dynamic gmin |
| L2 | Bright | Completes | 442.370000 | 808963 | 197124 | 19.593 | 4.586 | transient fallback |
| L2 | Driven low-pass | Completes | 186.935000 | 450221 | 87484 | 16.270 | 0.876 | dynamic gmin |
| L3 | Plain | Completes | 251.879000 | 617882 | 114272 | 15.608 | 0.007 | dynamic gmin |
| L3 | Bright | Completes | 593.265000 | 1383451 | 290917 | 17.375 | 0.792 | transient fallback |
| L3 | Driven low-pass | Completes | 208.914000 | 609461 | 110073 | 15.298 | 0.089 | dynamic gmin |
| L4 | Plain | simulator-failure | 1.806880 | 2099 | 567 | 21.268 | 0.232 | transient fallback (transient failed) |

## Physical start

Times are absolute ms, measured after the previous release. Each VCO needs ten cycles within 0.1 percent of their mean and cycle to cycle; every envelope output needs its 10 ms released confirmation. All must be before the key.

| Rung | Case | C6 at 20 ms, V | VCO1 steady, ms | VCO2 steady, ms | EG1 released, ms | EG2 released, ms | Guard |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Plain | 4.193254589329 | 38.363882 | 39.701256 | 62.719476 | 50.408552 | Pass |
| L2 | Bright | 4.193254360736 | 29.115911 | 24.589558 | 62.021243 | 49.791406 | Pass |
| L2 | Driven low-pass | 4.193254589329 | 38.361346 | 39.699356 | 62.720030 | 50.408868 | Pass |
| L3 | Plain | 4.193254589329 | 39.681872 | 39.704389 | 62.726737 | 50.408602 | Pass |
| L3 | Bright | 4.193254360736 | 29.119265 | 24.591841 | 62.020689 | 49.792815 | Pass |
| L3 | Driven low-pass | 4.193254589329 | 39.679925 | 39.702427 | 62.727373 | 50.408969 | Pass |
| L4 | Plain | — | — | — | — | — | No complete trace |

## Absolute measures

| Rung | Case | VCO1 period, ms | VCO2 period, ms | Output period, ms | Attack, ms | Decay, ms | Release, ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Plain | 1.812122805 | 1.813399182 | — | 4.256656784 | 47.198631190 | 2.088544922 |
| L2 | Bright | 0.907793983 | 0.454565893 | — | 0.947966687 | 3.270470781 | 64.231570429 |
| L2 | Driven low-pass | 1.812124331 | 1.813416409 | — | — | — | — |
| L3 | Plain | 1.812356478 | 1.813476478 | — | 4.398672335 | 47.036006933 | 2.160332652 |
| L3 | Bright | 0.907984286 | 0.454660275 | — | 0.948422474 | 3.266657294 | 63.204747838 |
| L3 | Driven low-pass | 1.812354933 | 1.813470482 | — | — | — | — |

Native VCO periods remain available for both driven runs. The independent output period reports `unsteady or ambiguous output period`; dependent envelope times, harmonic levels and aligned residual are withheld. Both misses disqualify a rung and the walk continues.

| Rung | Case | VCO1 ppm against L3 | VCO2 ppm against L3 |
| --- | --- | --- | --- |
| L2 | Plain | 128.934 | 42.623 |
| L2 | Bright | 209.589 | 207.589 |
| L2 | Driven low-pass | 127.239 | 29.818 |
| L3 | Plain | 0.000 | 0.000 |
| L3 | Bright | 0.000 | 0.000 |
| L3 | Driven low-pass | 0.000 | 0.000 |

## Plain: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | -40.034265 | -51.608947 | -53.364168 | -54.955793 | -57.300467 | -60.674501 | -62.944036 | -62.874741 | -63.266959 | -65.111031 |
| L3 | -39.697285 | -51.327812 | -53.325370 | -56.741143 | -59.476450 | -61.223374 | -63.330029 | -65.568315 | -67.258375 | -68.176887 |

## Bright: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | -113.450850 | -103.558984 | -120.682236 | -108.141451 | -123.504403 | -112.785752 | -128.535182 | -120.014374 | -140.904900 | -121.541160 |
| L3 | -114.034538 | -103.364112 | -122.206994 | -108.070061 | -124.131162 | -113.347204 | -127.399938 | -120.826994 | -132.605964 | -120.582840 |

## Driven low-pass: ten harmonic levels, dB re 1 V

Unavailable because the independent output period is unresolved.

## Errors against the tightest completed measure set

L3 is the tightest completed setting for plain and bright. Their self-comparisons pass by construction. No completed driven run has a resolved independent output period, so there is no common all-case measure set. Partial traces are excluded and no half-step proof exists.

| Rung | Case | VCO1 ppm | VCO2 ppm | Output ppm | Attack error % | Decay error % | Release error % | Largest harmonic error dB | Residual dB | All targets and guard |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Plain | 128.934 | 42.623 | — | 3.2286 | 0.3457 | 3.3230 | 3.99142 | -14.459 | No |
| L2 | Bright | 209.589 | 207.589 | — | 0.0481 | 0.1167 | 1.6246 | 8.29894 | -60.010 | No |
| L2 | Driven low-pass | — | — | — | — | — | — | — | — | unsteady or ambiguous output period |
| L3 | Plain | 0.000 | 0.000 | — | 0.0000 | 0.0000 | 0.0000 | 0.00000 | -205.483 | Yes |
| L3 | Bright | 0.000 | 0.000 | — | 0.0000 | 0.0000 | 0.0000 | 0.00000 | -233.446 | Yes |
| L3 | Driven low-pass | — | — | — | — | — | — | — | — | unsteady or ambiguous output period |
| L4 | Plain | — | — | — | — | — | — | — | — | excluded run: "simulator-failure" |

## Plain: ten harmonic errors, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | 0.336979 | 0.281135 | 0.038798 | 1.785350 | 2.175983 | 0.548873 | 0.385993 | 2.693575 | 3.991416 | 3.065856 |
| L3 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |

## Bright: ten harmonic errors, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | 0.583688 | 0.194872 | 1.524758 | 0.071390 | 0.626758 | 0.561452 | 1.135244 | 0.812620 | 8.298936 | 0.958321 |
| L3 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |

## Driven low-pass: ten harmonic errors, dB

Unavailable because the independent output period is unresolved.

## Simulator stop

L4 plain's exact diagnostic is:

```text
doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5
```

The last saved time is 2.426788080169 ms. The operating-point fallback
completes after the three accepted homotopy warnings; the subsequent
transient fails. A zero process exit and final batch marker do not pass
the log or coverage gates. The run reports 1.806880 analysis CPU s and
1.813 child CPU s, with 2099 accepted and 567 rejected points (21.268 percent).
Its minimum saved step is 0.232356669 ps and its final saved step is
1.616774111 ns; neither is the attempted 2.5e-18 s step in the diagnostic.
The trace ends before 20 ms, so C6's required hold check and the pre-key
settling guards are unavailable. [Native evidence](../work/convergence-d32-study/L4-plain/failure-evidence.json)
retains the finite partial trace's steps and final saved voltages.
The cause is not established. No further simulation, remedy, card, part,
trim or option change follows the collapse.

The remaining L4 cases, L5 through L7 and the planned revised-card L0/L1
runs are not started. No reference choice, proof, trapezoidal cross-check,
preview setting, speed-up or approved lab constant is produced.
The note's default solver options remain provisional.

## Half-step proof


No reference setting is proved yet.

## Preview

No preview setting is selected yet.

## Trapezoidal cross-check


The recorded study status is **failed**. unaccepted voice diagnostic: doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5

[Required debug checks](../work/convergence-d32-study/checks.md) retain commands, results and output. The [passing D31 note on the previous cards](../work/convergence-d31-note/README.md) retains the prerequisite full note, pitch, settling and cost.

The note renderer carries the recorded solver options and maximum step through simulation, export and retained-note reanalysis.

All 103 required debug workspace tests pass. The check record retains formatting and Clippy results.

The [retained-data table renderer](../work/convergence-d32-study/render-report.py), [comparison reader](../work/convergence-d32-study/bounded-comparisons.rs), and [native evidence reader](../work/convergence-d32-study/native-evidence.rs) start no simulator analysis.
The exact [study record](../work/convergence-d32-study/study.json) records attempted order and the stop.
