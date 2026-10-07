# Convergence study: stopped on the L2 timestep collapse

The lead clarifies that a numerical measure or start-guard miss is a rung
result, not a stop. The worker therefore continued beyond L0 bright's
0.108633 percent adjacent-period jitter. L1 passes every start guard in
all three cases. The walk then stops at an actual timestep collapse in
L2 driven low-pass, under the clarified simulator-error rule.

The three cases are plain, bright and driven low-pass. Plain keeps the
note's default panel and provisional trims. Bright uses both highest
ranges, both sawtooth waveforms and open filters. Driven low-pass uses
VCO1 sawtooth at level 10 (fraction 1), VCO2 at 0, low-pass cutoff 5
(0.5) and peak 10 (1), and the high-pass open (cutoff 0). All retain
D28's previous note held until 20 ms and released over 10 us, D29's
thirteen connected sections, and unchanged parts, cards, trims and rails.
The new key presses at 70.014 ms and releases from 190.014 to 190.024 ms.
Each case requests 0.3 s under a 1200 CPU s limit on omarchy, ngspice 47,
at nice 19 and ionice class 3 through the kit's shared slots and timing lock.

The low-pass self-oscillation check is **pending factory 7-4 calibration**
of VR8. It will be added afterwards as a check of the eventual choice.
This worker did not investigate the circuit question or change a trim.

## Ladder and every run's cost

The two retained L0 plain and bright traces are reused after checking their
exact decks, analyses, simulator, machine and options. Seven new study
transients ran; there are nine attempted case/rung combinations in total.
Separate evaluation files retain guards and measures even for a completed
rung that misses a guard. CPU-limited runs are separately identified from
simulator errors by child CPU accounting and exit status. No CPU limit is
reached in this record.

| Rung | reltol | trtol | Maximum step | Result |
|---|---|---|---|---|
| L0 | 1e-3 | 7 | 4 us | All transients complete; bright misses its start guard. |
| L1 | 1e-3 | 7 | 2 us | All transients complete; every guard and measure resolves. |
| L2 | 1e-4 | 7 | 2 us | Plain and bright complete; driven low-pass collapses at 231.022 ms. |
| L3 | 1e-4 | 1 | 2 us | Not run after the simulator failure. |
| L4 | 1e-5 | 1 | 2 us | Not run after the simulator failure. |
| L5 | 1e-5 | 1 | 1 us | Not run after the simulator failure. |
| L6 | 1e-6 | 1 | 1 us | Not run after the simulator failure. |
| L7 | 1e-6 | 1 | 0.5 us | Not run after the simulator failure. |

| Run | Result | Reported analysis CPU s | Accepted / rejected |
|---|---|---|---|
| L0 plain | Full; guard passes | 83.572300 | 136911 / 27575 |
| L0 bright | Full; guard misses | 185.138000 | 217266 / 57626 |
| L0 lp-driven | Full; guard passes | 86.446400 | 137132 / 27627 |
| L1 plain | Full; guard passes | 98.057200 | 208329 / 26567 |
| L1 bright | Full; guard passes | 195.622000 | 283781 / 54915 |
| L1 lp-driven | Full; guard passes | 96.895100 | 207910 / 26290 |
| L2 plain | Full; guard passes | 202.572000 | 396955 / 74418 |
| L2 bright | Full; guard passes | 311.690000 | 553152 / 126670 |
| L2 lp-driven | Timestep collapse; short | 144.563000 | 302861 / 56474 |

The [study tables](../work/convergence-driven-study/README.md) retain each
operating-point stage, minimum saved step, hold voltage, settling time,
absolute period, envelope time, ten harmonic levels, ten harmonic errors
and aligned residual. They define the common measurement methods.

## Simulator failure

L2 driven low-pass completes dynamic gmin stepping, then aborts:

```text
doAnalyses: TRAN:  Timestep too small; time = 0.231022, timestep = 2.5e-18: trouble with j2sk30agr-instance j_keyboard_j23
```

Its last saved time is 231.021561296756 ms, short of 300 ms. The log gate
rejects the error even though ngspice exits with status zero and prints
a final batch marker. Child CPU accounting records 144.389 s; ngspice's
reported analysis cost is 144.563 s. Its smallest saved step is
0.098365760 ps at 174.140345188555 ms; its final saved step is
0.156208380 ps, distinct from the attempted 2.5e-18 s step in the error.

[Native bounded evidence](../work/convergence-driven-study/L2-lp-driven/failure-evidence.json)
shows C6 is 4.193254589345 V at 20 ms. VCO1 and VCO2 meet their start
conditions at 39.754675 and 39.782329 ms; EG1 and EG2 confirm released
at 62.727103 and 50.409734 ms, before the key. The collapse occurs about
41 ms after the new key finishes releasing. Its cause is not established.
No further rung, remedy, changed start, part, card or trim was tried.
The short trace supplies no accepted study output measures or audio.

## Bounded measures against L1

L1 is the tightest completed common rung so far, not an approved reference.
Its self-comparison passes by construction; it has no half-step proof.
The completed L2 plain and bright measures differ materially from L1;
these values do not establish the reason. Targets remain 10 ppm for each
VCO period and the driven output period, 0.1 percent for output envelope
times, 0.1 dB for every harmonic and at most -70 dB for residual. Preview
requires at most -40 dB plus every start guard in all three cases.

| Run | VCO1 / VCO2 period error, ppm | Output period error, ppm | Attack / decay / release error, percent | Largest harmonic error, dB | Aligned residual, dB |
|---|---|---|---|---|---|
| L0 plain | 176.008 / 256.863 | — | 0.0029 / 0.0136 / 0.4915 | 9.148653 | -58.079 |
| L0 bright | 252.217 / 292.964 | — | 0.1136 / 0.1949 / 2.5286 | 0.266602 | -36.203 |
| L0 lp-driven | 187.424 / 214.965 | 187.3377 | 0.0009 / 0.0142 / 0.2691 | 0.106456 | -65.621 |
| L1 plain | 0.000 / 0.000 | — | 0.0000 / 0.0000 / 0.0000 | 0.000000 | -232.686 |
| L1 bright | 0.000 / 0.000 | — | 0.0000 / 0.0000 / 0.0000 | 0.000000 | -202.999 |
| L1 lp-driven | 0.000 / 0.000 | 0.0000 | 0.0000 / 0.0000 / 0.0000 | 0.000000 | -243.790 |
| L2 plain | 212.202 / 519.937 | — | 358.7006 / 1360.6573 / 96.7904 | 72.834367 | 30.800 |
| L2 bright | 259.645 / 292.997 | — | 0.2119 / 2.9852 / 12.5458 | 3.558864 | -8.339 |
| L2 lp-driven | — | — | — | — | Short trace rejected. |

| L1 case | VCO1 / VCO2 periods, ms | Output period, ms | Output attack / decay / release, ms |
|---|---|---|---|
| plain | 1.811741899 / 1.814348225 | — | 1.079927133 / 3.186662140 / 65.663891167 |
| bright | 0.907596666 / 0.454703632 | — | 4.676148726 / 46.999567380 / 1.258221148 |
| lp-driven | 1.811759585 / 1.814361244 | 1.815129118 | 1.191852994 / 15.407038878 / 76.370318371 |

| Harmonic | Plain L1, dB re 1 V | Bright L1, dB re 1 V | Driven low-pass L1, dB re 1 V |
|---|---|---|---|
| 1 | -98.240460 | -51.191446 | -93.469404 |
| 2 | -106.479382 | -40.394332 | -99.143726 |
| 3 | -115.390183 | -54.870477 | -102.139019 |
| 4 | -112.000071 | -48.032258 | -105.312165 |
| 5 | -132.789904 | -63.529053 | -107.086512 |
| 6 | -116.118276 | -54.764095 | -108.369595 |
| 7 | -124.351313 | -67.724881 | -109.976476 |
| 8 | -119.686795 | -60.772583 | -111.177308 |
| 9 | -118.534020 | -74.983026 | -112.006586 |
| 10 | -136.142901 | -61.884739 | -112.989036 |

No reference choice, half-step proof, trapezoidal cross-check, preview
setting, speed-up or ReferenceOptions/PreviewOptions constant is produced
or claimed. The lab has an option-aware note-rendering path that records
and validates its maximum step, including during retained-note reanalysis;
the note's existing default options remain provisional until a choice is proved.

The [passing D31 full note](../work/convergence-d31-note/README.md) remains
the prerequisite: C6 4.193254367616 V, both VCOs steady by 39.965065 ms,
both envelopes confirmed by 62.022598 ms, output pitch 551.091954 Hz.
Its 502.906 CPU s for 1.570014 s is 320.319437 CPU s/s, 6.773146 percent
above the twelve-section note's rounded 300 CPU s/s.

All 96 required debug workspace tests pass with ngspice required; formatting
and workspace Clippy pass. Eight convergence tests enforce measurements,
finite and short input guards, case settings, every numerical target,
disqualification after a start miss, and strict CPU-limit classification.
The [check record](../work/convergence-driven-study/checks.md) retains commands
and output. Exact decks, logs, settings, native evidence and readers remain
in the study directory; rawfiles remain locally and are ignored.
The earlier [untrimmed self-oscillation record](../work/convergence-study/README.md)
remains historical evidence, not an active study case.
