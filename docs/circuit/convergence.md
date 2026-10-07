# Convergence study: bright startup guard failed

The study now uses the plain note, the bright note and a driven low-pass
note. The owner replaces the untrimmed self-oscillation case with VCO1
sawtooth at level 10, VCO2 at 0, low-pass cutoff 5 and peak 10, and the
high-pass open. Panel numbers map to the existing electrical fractions:
levels 1 and 0, cutoff 0.5, peak 1 and high-pass cutoff 0. All three keep
D28's held start, D29's thirteen connected sections and the existing trims.
The low-pass self-oscillation check is **pending factory 7-4 calibration**
of VR8. It will be added afterwards as a check of the eventual choice;
this study does not investigate that circuit question.

The [D31 note](../work/convergence-d31-note/README.md) passes. C6 is
4.193254367616 V at 20 ms; both VCOs are steady by 39.965065 ms and both
envelopes finish release confirmations by 62.022598 ms, before the key
at 70.014 ms. Output pitch is 551.091954 Hz. The full 1.570014 s costs
502.906 CPU s, or 320.319437 CPU s per simulated second, 6.773146 percent
above the twelve-section note's rounded 300 CPU s/s.

## Bounded walk

Each study case requests 0.3 s, including a 120 ms new-key hold. The new
key presses at 70.014 ms, after the unchanged physical-start conditions
must pass. Runs use ngspice 47 on omarchy, sequentially at nice 19 under
ionice class 3, through the kit's shared slots and timing lock, each with
a 1200 CPU s bound. L0 is Gear order 2, reltol 1e-3, trtol 7, maximum
step 4 us. No part, card, trim or rail was changed.

| Run | Result | CPU s | Accepted / rejected | Smallest saved step | C6 at 20 ms |
|---|---|---|---|---|---|
| Plain L0 | Passes and produces preliminary measures. | 83.572300 | 136911 / 27575 | 41.457587 ps | 4.193254367621 V |
| Bright L0 | Transient completes; pre-key VCO2 readiness fails. | 185.138000 | 217266 / 57626 | 26.686700 ps | 4.193254589346 V |

Both transients reach 0.3 s and pass the exact D31 homotopy-log gate,
with no other warning, error, NaN, timestep collapse or short trace.
Plain completes through transient operating-point fallback; bright
through dynamic gmin stepping. Bright fails D28's pre-key physical guard:
VCO2's final ten cycles have a maximum adjacent-period change of
0.108632633 percent, above the unchanged 0.1 percent limit. The two
periods are 454.388131653161 and 454.881745443600 us. Its deviation from
the mean is 0.080633192 percent, which passes. VCO1 passes both limits;
EG1 and EG2 finish release confirmations at 62.724291 and 50.410886 ms.
VCO2 had earlier qualified cycles; it fails the final pre-key window.
The cause of that variation is not established. The worker stops here.

The [bounded report](../work/convergence-driven-study/README.md) holds
the exact error, native cycle times, startup evidence, costs, preliminary
plain periods, output timings and all ten harmonic levels. The driven
low-pass case and all later rungs were not run after this failure.
The earlier [untrimmed self-oscillation record](../work/convergence-study/README.md)
remains historical evidence, not an active study case.

## Measures, ladder and pending choice

The lab's common measures and six tests are implemented. Targets are
10 ppm for each VCO period and the driven output period, 0.1 percent for
output envelope times, 0.1 dB for every one of the first ten harmonics,
and a period-aligned residual at most -70 dB; preview uses -40 dB.
The report defines the independent output-period detector, Fourier and
alignment methods, finite-data checks and measurement resolution.
No comparison against a tight all-case reference has been reached.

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

No reference choice, half-step proof, trapezoidal cross-check, preview
setting, speed-up or ReferenceOptions/PreviewOptions constant is produced
or claimed. The note's existing default options remain provisional.
All 94 required debug workspace tests pass with ngspice required; formatting
and workspace Clippy pass. The required checks and their logs are in the
[check record](../work/convergence-driven-study/checks.md).
Earlier authorised gate changes and bounded experiments remain in
[the D30 Norton report](../work/convergence-d30-norton/README.md),
[the D30 smoothing report](../work/convergence-d30/README.md),
[the start comparison](../work/convergence-start-comparison/README.md),
[the D29 report](../work/convergence-d29/README.md),
[the D28 report](../work/convergence-d28/README.md),
[the isolation report](../work/convergence-isolation/README.md) and
[the initial check record](../work/convergence-start/checks.md).
