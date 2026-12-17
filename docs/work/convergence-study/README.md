# D31 convergence study: stopped at the low-pass period

The [accepted D31 note](../convergence-d31-note/README.md) passes before
the study. It confirms the 20 ms hold voltage, both released envelopes
and both steady VCOs before the new key. The gate accepts only a complete,
ordered homotopy stage; named tests reject an added singular-matrix line
and a missing fallback completion. Parts, cards, trims and rails remain
unchanged. The study changes only the specified panel settings, note
length and solver settings.

Every case requests 0.3 s, holds the previous key until 20 ms, releases
it over 10 us, presses the new key at 70.014 ms and releases it at
190.014 to 190.024 ms. The shortened 120 ms key hold leaves an output
release interval in the 0.3 s case. The plain case keeps the note's default
panel and provisional trims. The low-pass case sets peak to 1, cutoff to
0.5 and both VCO mixer levels to zero. The bright case sets both ranges
to their highest position, both waveforms to saw and the filters open.
Only the plain and low-pass cases ran; the bright case was not started.

All actual runs are sequential on the Linux workstation with ngspice 47, at nice 19
under ionice class 3, through the kit's four slots and shared timing lock.
Each has a 600 CPU s bound. L0 uses Gear order 2, reltol 1e-3, trtol 7
and a 4 us maximum step. Both transient analyses reach 0.3 s and accept
the exact D31 transient operating-point fallback. Neither has a singular
matrix, timestep collapse, unaccepted warning, error, NaN or short trace.
Their D28 startup checks pass before the key.

| Case at L0 | Result | CPU s | Accepted / rejected | Smallest saved step | C6 at 20 ms |
|---|---|---|---|---|---|
| plain | Completes and produces preliminary measures. | 85.909500 | 136911 / 27575 | 41.457587 ps | 4.193254367621 V |
| lp-oscillation | Transient completes; filter period measurement fails. | 85.746600 | 137101 / 27585 | 42.204740 ps | 4.193254367629 V |

The study stops on the low-pass measurement, whose exact error is
`fewer than five pitch periods`. The failed period is `lp_out`, not either
VCO: in the 130.014 to 185.014 ms measurement window, VCO1 has 31 rising
midrange crossings and 30 periods; VCO2 has 30 crossings and 29 periods.
Their measured frequencies are 552.068257 and 551.247489 Hz.
The low-pass output has zero rising midrange crossings. It falls from
0.323121852213 V to 0.200983444162 V; its largest positive
native increment in that window is 5.546566428372e-09 V.
The complete 0.3 s trace also has zero rising midrange crossings, with
`lp_out` spanning 0.044699042151 to 0.512775899595 V. There is no measurable
self-oscillation period at this setting and within this bounded trace.
This does not identify why the specified filter setting fails to oscillate.

The [native trace summaries](L0-lp-oscillation/trace-evidence.json) retain
four windows for both VCOs, filter and output. [The reader](trace-measures.rs)
checks the existing native rawfile and starts no simulation. The
[low-pass settings](L0-lp-oscillation/settings.json),
[log](L0-lp-oscillation/ngspice.log), exact deck and [study status](study.json)
retain the failure, options, startup, costs and coverage. No further case,
tighter rung, kick, trim, card or other remedy was tried. The initial
relative-path launch error was corrected in 6f9db29 before any circuit
analysis started; its files remain under target/convergence for diagnosis.

The common lab measurement path uses native rising midrange crossings
for periods. For output measures it interpolates at 768 kHz, applies the
existing 513-tap Blackman low-pass at 44 kHz, then samples at 96 kHz.
Output timings use centred one-period RMS with local DC removed.
The ten Fourier amplitudes integrate exactly twenty primary periods on
an 8192-point phase grid, in dB re 1 V, without amplitude normalisation.
Residual comparisons align the primary period and minimise a constant
phase offset over 130.014 to 185.014 ms, using a 64-tap fractional-delay
kernel; window DC is removed and amplitude is retained. Both VCO periods
are measured independently, and a second VCO is not separately warped.
No reference comparison was reached.

The plain L0 preliminary periods are 1.811423018627e-03 s
and 1.813882185237e-03 s, or 552.052165 and 551.303722 Hz.
Computed output attack, decay and release are 1.079959, 3.187097 and
65.341156 ms, with a 1.8125 ms RMS window. These are provisional output
measures, not envelope-capacitor times or converged reference values.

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

The planned walk is retained below. There is no tightest completed setting
across all three cases, so no period-error, timing-error, harmonic-error
or residual comparison is available. No half-step proof, trapezoidal
cross-check, preview speed-up or reference/preview constants were produced.
The lab's note still uses the provisional default options.

| Rung | reltol | trtol | Maximum step | Result |
|---|---|---|---|---|
| L0 | 0.001 | 7 | 4 us | Plain measured; low-pass period failure; bright not run. |
| L1 | 0.001 | 7 | 2 us | Not run after the measurement failure. |
| L2 | 0.0001 | 7 | 2 us | Not run after the measurement failure. |
| L3 | 0.0001 | 1 | 2 us | Not run after the measurement failure. |
| L4 | 1e-05 | 1 | 2 us | Not run after the measurement failure. |
| L5 | 1e-05 | 1 | 1 us | Not run after the measurement failure. |
| L6 | 1e-06 | 1 | 1 us | Not run after the measurement failure. |
| L7 | 1e-06 | 1 | 0.5 us | Not run after the measurement failure. |

All 93 required debug workspace tests pass, with ngspice required. The
five convergence tests enforce known harmonic levels, period and phase
alignment that retains amplitude error, each numerical target, and
NaN, missing and short inputs. Formatting and workspace Clippy pass.
The [check record](checks.md) retains every command and output. The worker
stopped at the first failed study measurement, as instructed.
