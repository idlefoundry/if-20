# Three-case convergence study

This study uses the D32 2SK30A cards merged from main at b158e24.
The eight-rung walk begins at L2, completes L2 through L7, then reruns L0
and L1 with these same cards. Previous-card runs remain historical.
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

| Rung | reltol | trtol | Maximum step, us |
| --- | --- | --- | --- |
| L0 | 0.001 | 7 | 4.000 |
| L1 | 0.001 | 7 | 2.000 |
| L2 | 0.0001 | 7 | 2.000 |
| L3 | 0.0001 | 1 | 2.000 |
| L4 | 1e-05 | 1 | 2.000 |
| L5 | 1e-05 | 1 | 1.000 |
| L6 | 1e-06 | 1 | 1.000 |
| L7 | 1e-06 | 1 | 0.500 |

## Every run

| Rung | Case | Transient | Analysis CPU s | Accepted | Rejected | Rejected fraction % | Smallest saved step, ps | Completed operating-point stage |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Plain | Completes | 214.000000 | 455216 | 89268 | 16.395 | 0.009 | dynamic gmin |
| L2 | Bright | Completes | 442.370000 | 808963 | 197124 | 19.593 | 4.586 | transient fallback |
| L2 | Driven low-pass | Completes | 186.935000 | 450221 | 87484 | 16.270 | 0.876 | dynamic gmin |
| L3 | Plain | running | — | — | — | — | — | dynamic gmin (transient failed) |

## Physical start

Times are absolute ms, measured after the previous release. Each VCO needs ten cycles within 0.1 percent of their mean and cycle to cycle; every envelope output needs its 10 ms released confirmation. All must be before the key.

| Rung | Case | C6 at 20 ms, V | VCO1 steady, ms | VCO2 steady, ms | EG1 released, ms | EG2 released, ms | Guard |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Plain | 4.193254589329 | 38.363882 | 39.701256 | 62.719476 | 50.408552 | Pass |
| L2 | Bright | 4.193254360736 | 29.115911 | 24.589558 | 62.021243 | 49.791406 | Pass |
| L2 | Driven low-pass | 4.193254589329 | 38.361346 | 39.699356 | 62.720030 | 50.408868 | Pass |
| L3 | Plain | — | — | — | — | — | No complete trace |

## Absolute measures

| Rung | Case | VCO1 period, ms | VCO2 period, ms | Output period, ms | Attack, ms | Decay, ms | Release, ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | Plain | 1.812122805 | 1.813399182 | — | 4.256656784 | 47.198631190 | 2.088544922 |
| L2 | Bright | 0.907793983 | 0.454565893 | — | 0.947966687 | 3.270470781 | 64.231570429 |
| L2 | Driven low-pass | — | — | — | — | — | unsteady or ambiguous output period |

## Plain: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | -40.034265 | -51.608947 | -53.364168 | -54.955793 | -57.300467 | -60.674501 | -62.944036 | -62.874741 | -63.266959 | -65.111031 |

## Bright: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L2 | -113.450850 | -103.558984 | -120.682236 | -108.141451 | -123.504403 | -112.785752 | -128.535182 | -120.014374 | -140.904900 | -121.541160 |

## Driven low-pass: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |


No tightest all-case comparison is available yet.

## Half-step proof


No reference setting is proved yet.

## Preview

No preview setting is selected yet.

## Trapezoidal cross-check


The recorded study status is **running**. 

[Required debug checks](checks.md) retain commands, results and output. The [passing D31 note](../convergence-d31-note/README.md) retains the prerequisite full note, pitch, settling and cost.

The note renderer carries the recorded solver options and maximum step through simulation, export and retained-note reanalysis.

All 103 required debug workspace tests pass. The check record retains formatting and Clippy results.
