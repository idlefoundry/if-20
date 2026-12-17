# Three-case convergence study

The lead clarifies that a numerical measure or start-guard miss is a rung result,
not a study stop. The planned eight-rung walk includes the plain,
bright and driven low-pass cases at every rung. The continuation stops
at an actual timestep collapse in L2 driven low-pass; L3 through L7
are not run after that simulator failure. Only simulator errors or timestep
collapse stop the walk; a CPU-limited rung is recorded and disqualified.
The study is bounded to 1200 CPU s per transient, through the kit's
shared slots and timing lock, at nice 19 and ionice class 3 on the Linux workstation.
All comparisons use ngspice 47 on this one machine. Exact decks, logs,
settings and native step summaries are retained. Native rawfiles and
wrappers remain locally and are ignored. The two original L0 traces
are reused after checking their exact decks, analyses, machine, simulator
and options; original settings remain unchanged, with separate evaluation records.

The cases each request 0.3 s, holding the previous key until 20 ms,
releasing it from 20.000 to 20.010 ms, pressing the new key at 70.014 ms
and releasing it from 190.014 to 190.024 ms. Plain uses the note's default
panel and provisional trims. Bright sets both highest ranges, both sawtooth
waveforms and open filters. Driven low-pass sets VCO1 sawtooth at level
10 (fraction 1), VCO2 at 0, low-pass cutoff 5 (0.5), peak 10 (1) and the
high-pass open (cutoff 0). D29's thirteen connected sections, all parts,
cards, trims and rails remain unchanged. The low-pass self-oscillation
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

| Rung | Case | Transient | Analysis CPU s | Accepted | Rejected | Smallest saved step, ps | Completed operating-point stage |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | Completes | 83.572300 | 136911 | 27575 | 41.458 | transient fallback |
| L0 | Bright | Completes | 185.138000 | 217266 | 57626 | 26.687 | dynamic gmin |
| L0 | Driven low-pass | Completes | 86.446400 | 137132 | 27627 | 41.256 | transient fallback |
| L1 | Plain | Completes | 98.057200 | 208329 | 26567 | 41.307 | transient fallback |
| L1 | Bright | Completes | 195.622000 | 283781 | 54915 | 1.416 | dynamic gmin |
| L1 | Driven low-pass | Completes | 96.895100 | 207910 | 26290 | 40.794 | transient fallback |
| L2 | Plain | Completes | 202.572000 | 396955 | 74418 | 0.048 | dynamic gmin |
| L2 | Bright | Completes | 311.690000 | 553152 | 126670 | 0.096 | dynamic gmin |
| L2 | Driven low-pass | simulator-failure | 144.563000 | 302861 | 56474 | 0.098 | dynamic gmin (transient failed) |

## Physical start

Times are absolute ms, measured after the previous release. Each VCO needs ten cycles within 0.1 percent of their mean and cycle to cycle; every envelope output needs its 10 ms released confirmation. All must be before the key.

| Rung | Case | C6 at 20 ms, V | VCO1 steady, ms | VCO2 steady, ms | EG1 released, ms | EG2 released, ms | Guard |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | 4.193254367621 | 39.931582 | 39.961222 | 62.023888 | 49.788634 | Pass |
| L0 | Bright | 4.193254589346 | — | — | — | — | vco2_ramp is not steady over ten cycles: mean-period spread 0.0008063319239204336, cycle-to-cycle change 0.001086326327766285 |
| L0 | Driven low-pass | 4.193254367629 | 39.930655 | 39.962249 | 62.028014 | 49.789437 | Pass |
| L1 | Plain | 4.193254367616 | 39.936123 | 39.964845 | 62.023097 | 49.787590 | Pass |
| L1 | Bright | 4.193254589344 | 29.296241 | 24.802727 | 62.722307 | 50.408166 | Pass |
| L1 | Driven low-pass | 4.193254367614 | 39.936218 | 39.964575 | 62.022929 | 49.787812 | Pass |
| L2 | Plain | 4.193254589344 | 38.222035 | 38.248243 | 62.722574 | 50.410268 | Pass |
| L2 | Bright | 4.193254589345 | 29.637728 | 24.678415 | 62.722858 | 50.409524 | Pass |
| L2 | Driven low-pass | 4.193254589345 | 39.754675 | 39.782329 | 62.727103 | 50.409734 | Pre-key pass in partial trace; run aborted |

L0 bright is a completed transient with a guard miss: its last pre-key VCO2 adjacent-period change is 0.108632633 percent, above 0.1 percent. [Retained native evidence](L0-bright/startup-evidence.json) contains the cycle times. This result is disqualified and the ladder continues.

## Absolute measures

| Rung | Case | VCO1 period, ms | VCO2 period, ms | Output period, ms | Attack, ms | Decay, ms | Release, ms |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | 1.811423019 | 1.813882185 | — | 1.079958882 | 3.187096872 | 65.341156162 |
| L0 | Bright | 0.907367755 | 0.454570420 | — | 4.670838574 | 47.091172553 | 1.226405397 |
| L0 | Driven low-pass | 1.811420017 | 1.813971220 | 1.814789075 | 1.191842200 | 15.409229157 | 76.164791843 |
| L1 | Plain | 1.811741899 | 1.814348225 | — | 1.079927133 | 3.186662140 | 65.663891167 |
| L1 | Bright | 0.907596666 | 0.454703632 | — | 4.676148726 | 46.999567380 | 1.258221148 |
| L1 | Driven low-pass | 1.811759585 | 1.814361244 | 1.815129118 | 1.191852994 | 15.407038878 | 76.370318371 |
| L2 | Plain | 1.812126354 | 1.813404878 | — | 4.953632354 | 46.546214579 | 2.107551123 |
| L2 | Bright | 0.907832319 | 0.454570405 | — | 4.686058830 | 45.596535450 | 1.100366934 |

## Plain: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -98.426682 | -105.856919 | -117.951996 | -111.836782 | -126.512430 | -116.785842 | -120.153994 | -123.556506 | -117.592938 | -126.994248 |
| L1 | -98.240460 | -106.479382 | -115.390183 | -112.000071 | -132.789904 | -116.118276 | -124.351313 | -119.686795 | -118.534020 | -136.142901 |
| L2 | -39.696816 | -51.755885 | -53.709569 | -56.844678 | -59.955537 | -61.899582 | -64.306463 | -65.822643 | -67.392762 | -68.312867 |

## Bright: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -51.165955 | -40.387563 | -54.874428 | -48.032516 | -63.499472 | -54.743795 | -67.676858 | -60.864304 | -75.249628 | -62.001096 |
| L1 | -51.191446 | -40.394332 | -54.870477 | -48.032258 | -63.529053 | -54.764095 | -67.724881 | -60.772583 | -74.983026 | -61.884739 |
| L2 | -52.882525 | -40.952005 | -52.606615 | -47.534425 | -59.970189 | -54.961897 | -66.393481 | -58.573456 | -71.773145 | -61.476111 |

## Driven low-pass: ten harmonic levels, dB re 1 V

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | -93.407993 | -99.250182 | -102.115965 | -105.209394 | -107.189955 | -108.395269 | -109.875404 | -111.210465 | -112.073062 | -112.933992 |
| L1 | -93.469404 | -99.143726 | -102.139019 | -105.312165 | -107.086512 | -108.369595 | -109.976476 | -111.177308 | -112.006586 | -112.989036 |

## Errors against L1

L1 is the tightest completed all-case rung in this bounded record, not an approved reference. Its self-comparison passes by construction; no half-step proof exists. The failed partial trace is excluded.

| Rung | Case | VCO1 ppm | VCO2 ppm | Output ppm | Attack error % | Decay error % | Release error % | Largest harmonic error dB | Residual dB | All targets and guard |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | Plain | 176.008 | 256.863 | — | 0.0029 | 0.0136 | 0.4915 | 9.14865 | -58.079 | No |
| L0 | Bright | 252.217 | 292.964 | — | 0.1136 | 0.1949 | 2.5286 | 0.26660 | -36.203 | No |
| L0 | Driven low-pass | 187.424 | 214.965 | 187.338 | 0.0009 | 0.0142 | 0.2691 | 0.10646 | -65.621 | No |
| L1 | Plain | 0.000 | 0.000 | — | 0.0000 | 0.0000 | 0.0000 | 0.00000 | -232.686 | Yes |
| L1 | Bright | 0.000 | 0.000 | — | 0.0000 | 0.0000 | 0.0000 | 0.00000 | -202.999 | Yes |
| L1 | Driven low-pass | 0.000 | 0.000 | 0.000 | 0.0000 | 0.0000 | 0.0000 | 0.00000 | -243.790 | Yes |
| L2 | Plain | 212.202 | 519.937 | — | 358.7006 | 1360.6573 | 96.7904 | 72.83437 | 30.800 | No |
| L2 | Bright | 259.645 | 292.997 | — | 0.2119 | 2.9852 | 12.5458 | 3.55886 | -8.339 | No |
| L2 | Driven low-pass | — | — | — | — | — | — | — | — | simulator failure; partial trace is not an accepted study run |

## Plain: ten harmonic errors, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | 0.186222 | 0.622463 | 2.561814 | 0.163289 | 6.277475 | 0.667567 | 4.197319 | 3.869712 | 0.941082 | 9.148653 |
| L1 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| L2 | 58.543644 | 54.723497 | 61.680614 | 55.155394 | 72.834367 | 54.218694 | 60.044850 | 53.864152 | 51.141258 | 67.830035 |

## Bright: ten harmonic errors, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | 0.025491 | 0.006768 | 0.003950 | 0.000258 | 0.029580 | 0.020300 | 0.048023 | 0.091721 | 0.266602 | 0.116357 |
| L1 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| L2 | 1.691079 | 0.557673 | 2.263862 | 0.497833 | 3.558864 | 0.197802 | 1.331400 | 2.199128 | 3.209881 | 0.408628 |

## Driven low-pass: ten harmonic errors, dB

| Rung | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L0 | 0.061411 | 0.106456 | 0.023054 | 0.102771 | 0.103443 | 0.025674 | 0.101073 | 0.033157 | 0.066476 | 0.055044 |
| L1 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |

## Simulator failure and bounded evidence

L2 driven low-pass fails at the log's rounded 231.022 ms:

```text
doAnalyses: TRAN:  Timestep too small; time = 0.231022, timestep = 2.5e-18: trouble with j2sk30agr-instance j_keyboard_j23
```

The last saved time is 231.021561296756 ms, short of the requested 300 ms.
The run reports 144.563 analysis CPU s, accepts 302861 points and rejects
56474, under its 1200 CPU s bound. Child CPU accounting records 144.389 s.
Dynamic gmin stepping completes; the transient then aborts, despite a
zero process exit status and normal final batch marker. The log gate
rejects that error, and the finite-data gate rejects the short coverage.
The smallest saved step is 0.098365760 ps at 174.140345188555 ms; the
last saved step is 0.156208380 ps, while the error names an attempted
2.5e-18 s step. Those are separate observations.

[Retained native evidence](L2-lp-driven/failure-evidence.json) starts no
transient. It shows C6 at 20 ms is 4.193254589345 V, VCO1 and VCO2 meet
their start conditions at 39.754675 and 39.782329 ms, and EG1 and EG2
confirm released at 62.727103 and 50.409734 ms, before the 70.014 ms key.
The failure is later, 40.998 ms after the new key finishes releasing.
The saved-node slopes in the final microsecond are numerical diagnostics
near tiny saved steps, not a demonstrated cause or physical bandwidth.
The cause of the timestep collapse is not established. No remedy, altered
start, part, card, trim or additional rung was tried.

[Bounded comparisons](bounded-comparisons.json) and [their reader](bounded-comparisons.rs)
use only completed retained runs. The failed partial trace supplies no
approved output period, harmonics, envelope timing or residual. The
L2 plain and bright results differ materially from L1; the reported
metrics do not establish why. Selection cannot use L1's self-comparison
as proof of convergence.

## Half-step proof


No reference setting is proved yet.

## Preview

No preview setting is selected yet.

## Trapezoidal cross-check


The recorded study status is **failed**. unaccepted voice diagnostic: doAnalyses: TRAN:  Timestep too small; time = 0.231022, timestep = 2.5e-18: trouble with j2sk30agr-instance j_keyboard_j23

[Required debug checks](checks.md) retain commands, results and output. The [passing D31 note](../convergence-d31-note/README.md) retains the prerequisite full note, pitch, settling and cost.

The note renderer accepts explicit solver options and carries the recorded maximum step into export and retained-note reanalysis. Its default remains provisional; no approved reference or preview constant is created.

All 96 required debug workspace tests pass. The check record retains formatting and Clippy results.
