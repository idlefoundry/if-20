# Driven low-pass convergence study: stopped at bright startup

The owner replaces the self-oscillation case with a driven low-pass case.
The filter's self-oscillation check is pending the calibration worker's
factory 7-4 adjustment of VR8; this study does not investigate that circuit
question. The [passing D31 note](../convergence-d31-note/README.md) remains
the prerequisite. Parts, cards, trims and rails are unchanged here.

The three cases, in run order, are the plain note, the bright note and
the driven low-pass note. Plain keeps the note's default panel and
provisional trims. Bright uses both highest ranges, both sawtooth
waveforms and open filters. Driven low-pass uses VCO1 sawtooth at level
10 (electrical fraction 1), VCO2 at 0, low-pass cutoff 5 (0.5), peak
10 (1), and the high-pass open (cutoff 0). Every case requests 0.3 s,
with D28's previous key held until 20 ms and released over 10 us; the
new key presses at 70.014 ms and releases from 190.014 to 190.024 ms.
Both envelopes and both VCOs must meet the unchanged readiness check
after the previous release and before that press. Only plain and bright ran.

All actual runs are sequential on omarchy with ngspice 47, at nice 19
under ionice class 3, through the kit's four slots and shared timing lock.
Each has a 1200 CPU s bound. The larger bound allows for the later fine
steps and brightest case; it changes no solver setting. L0 uses Gear
order 2, reltol 1e-3, trtol 7 and a 4 us maximum step. Code is committed
in d0caab4; bb75cb7 changes only equivalent iterator syntax for Clippy.

| Run | Result | CPU s | Accepted / rejected | Smallest saved step | C6 at 20 ms |
|---|---|---|---|---|---|
| Plain L0 | Passes and produces preliminary measures. | 83.572300 | 136911 / 27575 | 41.457587 ps | 4.193254367621 V |
| Bright L0 | Transient completes; pre-key VCO2 readiness fails. | 185.138000 | 217266 / 57626 | 26.686700 ps | 4.193254589346 V |

Both transients reach 0.3 s and pass the exact D31 log gate, with no
singular matrix, timestep collapse, unaccepted warning, error, NaN or
short trace. Plain uses transient operating-point fallback; bright uses
completed dynamic gmin stepping. Plain's startup conditions all meet
by 62.023888 ms, before its key. Bright fails the physical-start check,
not the simulator or its log gate. Its exact error is:

```text
vco2_ramp is not steady over ten cycles: mean-period spread 0.0008063319239204336, cycle-to-cycle change 0.001086326327766285
```

The [retained-trace reader](startup-evidence.rs) starts no simulation.
The [native evidence](L0-bright/startup-evidence.json) repeats the same
readiness failure and records both VCOs' first qualified and final windows.

| Bright pre-key measure | VCO1 | VCO2 |
|---|---|---|
| First ten-cycle window meeting both period limits, ms | 20.207156 to 29.283913 | 24.795294 to 29.340971 |
| Final ten-cycle window, ms | 60.145668 to 69.223416 | 65.266529 to 69.814077 |
| Final window frequency, Hz | 1101.594734 | 2198.987162 |
| Maximum period deviation from mean, percent | 0.028191192 | 0.080633192 |
| Maximum adjacent-period change, percent | 0.037618097 | 0.108632633 |
| Limit for each of the last two measures, percent | 0.1 | 0.1 |

VCO2's 66.175640041073 ms crossing ends a 454.388131653161 us period;
the following 66.630521786517 ms crossing ends a 454.881745443600 us
period. Their change exceeds the adjacent-period limit. VCO2 had earlier
qualified cycles, so the failed condition is the final pre-key window.
The cause of that variation is not established by this bounded trace.
Both envelopes are released: EG1 and EG2 confirm at 62.724291 and
50.410886 ms. C6 at 20 ms remains 4.193254589346 V. The worker stops
at the failed guard; no altered timing, tolerance, part or trim was tried.

## Measuring code and preliminary plain measures

Native rising midrange crossings give each VCO's mean period over
130.014 to 185.014 ms. The output is interpolated at 768 kHz, low-pass
filtered at 44 kHz by the existing 513-tap Blackman kernel and sampled
at 96 kHz. Output envelope timings use centred one-period RMS with the
local mean removed. Harmonics integrate twenty primary periods on an
8192-point phase grid, as absolute amplitudes in dB re 1 V.
The period-aligned residual removes window DC, retains amplitude,
and fits one constant phase offset with a 64-tap fractional-delay kernel;
a second VCO is not separately warped. The driven case measures its own
SIGNAL OUT period: two centred one-period moving-mean subtractions remove
slow DC drift, followed by a zero-phase Blackman low-pass at 1.4 times
the approximate driving frequency. Rising zero crossings then measure
the output period independently. The bandpass is used only for detecting
output cycles; harmonics and residual use the original bandlimited samples.

The new named test recovers a 503.7 Hz output through slow DC drift when
given only an approximate 500 Hz filter-design frequency, within 5 ppm.
It also rejects nonfinite frequency and samples, silence and short input.
The case test enforces the prescribed driven panel; the comparison test
enforces the driven output's separate 10 ppm target, rejects its omission
and NaN, and retains every other target. All six convergence tests pass.

| Plain L0 preliminary measure | Value |
|---|---|
| VCO1 period | 1.811423018627e-3 s (552.052165 Hz) |
| VCO2 period | 1.813882185237e-3 s (551.303722 Hz) |
| Output attack, 10 to 90 percent | 1.079959 ms |
| Output decay toward sustain | 3.187097 ms |
| Output release, 90 to 10 percent | 65.341156 ms |
| RMS window | 1.8125 ms |

| Harmonic | Plain L0 level, dB re 1 V |
|---|---|
| 1 | -98.426681748 |
| 2 | -105.856918741 |
| 3 | -117.951996497 |
| 4 | -111.836781991 |
| 5 | -126.512429732 |
| 6 | -116.785842338 |
| 7 | -120.153994454 |
| 8 | -123.556506435 |
| 9 | -117.592937799 |
| 10 | -126.994248168 |

These are preliminary output measures, not converged values or envelope
capacitor timings. The bright output measures are not accepted after its
startup failure. The driven case has no transient or measured output yet.

## Ladder and unproved choice

| Rung | reltol | trtol | Maximum step | Result |
|---|---|---|---|---|
| L0 | 1e-3 | 7 | 4 us | Plain measured; bright startup fails; driven low-pass not run. |
| L1 | 1e-3 | 7 | 2 us | Not run after the failure. |
| L2 | 1e-4 | 7 | 2 us | Not run after the failure. |
| L3 | 1e-4 | 1 | 2 us | Not run after the failure. |
| L4 | 1e-5 | 1 | 2 us | Not run after the failure. |
| L5 | 1e-5 | 1 | 1 us | Not run after the failure. |
| L6 | 1e-6 | 1 | 1 us | Not run after the failure. |
| L7 | 1e-6 | 1 | 0.5 us | Not run after the failure. |

The targets remain 10 ppm for both VCO periods and the driven output
period, 0.1 percent for output envelope times, 0.1 dB for each of ten
harmonics and at most -70 dB for the aligned residual. Preview requires
at most -40 dB. No tightest completed all-case rung exists, so no accuracy
comparison, reference choice, half-step proof, trapezoidal cross-check,
preview setting or speed-up is available. No reference or preview constants
are selected; the lab's note keeps its provisional default setting.
Self-oscillation remains pending calibration as a later check of the choice.

Every exact deck, log, setting, CPU cost and native step summary is retained
in [plain](L0-plain/settings.json), [bright](L0-bright/settings.json) and
[study status](study.json). Rawfiles remain locally and are ignored.
The [check record](checks.md) holds the required debug verification.
All 94 required debug workspace tests, formatting and workspace Clippy pass.
