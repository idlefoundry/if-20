# Thirteen-section voice timing under D31

These are first-run measurements, at ngspice's default tolerances with Gear order 2
and a 2 us maximum step, at 25 degrees Celsius. The operating point has no .ic
or UIC. Each run uses plugin-kit-spice's four slots and shared timing lock.

The machine is the Linux workstation, AMD Ryzen 7 7800X3D 8-Core Processor. The simulator is ngspice-47.

| Simulated seconds | Analysis CPU seconds | CPU seconds per simulated second | Accepted points | Saved steps | CPU limit seconds |
|---|---|---|---|---|---|
| 0.02501 | 5.4223 | 216.80527788884444 | 13947.0 | 13946 | 120 |
| 0.07001 | 19.1135 | 273.01099842879586 | 43236.0 | 43235 | 120 |
| 1.570014 | 502.906 | 320.31943664196626 | 1074778.0 | 1074777 | 1745 |

For the 0.02501 s run, uptime before was `03:38:21 up 6 days, 14:21,  5 users,  load average: 2.31, 2.75, 3.94`; uptime after was `03:38:26 up 6 days, 14:21,  5 users,  load average: 2.29, 2.74, 3.93`.
The smallest saved step was 5.275637565693714e-11 s at 0.023629366853944535 s. The wall time, including slot waits
and parsing, was 5.461180954 s.


For the 0.07001 s run, uptime before was `03:38:26 up 6 days, 14:21,  5 users,  load average: 2.29, 2.74, 3.93`; uptime after was `03:38:46 up 6 days, 14:21,  5 users,  load average: 2.33, 2.72, 3.90`.
The smallest saved step was 4.136942871602045e-11 s at 0.043560708517212096 s. The wall time, including slot waits
and parsing, was 19.202425369 s.


For the 1.570014 s run, uptime before was `03:38:46 up 6 days, 14:21,  5 users,  load average: 2.33, 2.72, 3.90`; uptime after was `03:47:10 up 6 days, 14:30,  5 users,  load average: 3.76, 3.76, 3.95`.
The smallest saved step was 1.2385648062718246e-12 s at 1.1033622886181316 s. The wall time, including slot waits
and parsing, was 504.731865181 s.


D28 holds the previous note from 0 to 20 ms of transient, releasing it from
20.000 to 20.010 ms. Settling is measured after release. VCO1 and VCO2
meet their ten-cycle 0.1 percent period limits at 0.039936124579835176 s and 0.03996506458800423 s. EG1 and EG2
complete their 10 ms settling confirmations at 0.062022597686541385 s and 0.04978759676084105 s. The key is
pressed at 0.070014 s and held for 0.5 s. C6 at 20 ms is 4.1932543676156175 V.


Output pitch is 551.0919544907522 Hz by normalised autocorrelation. VCO1 and VCO2
are 551.9373145952993 Hz and 551.1694008617958 Hz. Output rise from 10 to 90 percent is 0.425510202350915 s.
No separate decay at SUSTAIN 1 is resolved; release from 90 to 10 percent
is 0.0018652963233063424 s.
The 60 dB release cutoff is 0.04791308333333333 s after key-off, using one-period centred
RMS with 0.0018125 s resolution. The WAV lasts 0.6179270833333333 s. This is shorter than the
simulated duration because the full tail verifies that the cutoff stays
below its threshold. The processing rate uses simulated duration.


The command ended with status complete. The full note and audio measurements completed.


The output directory retains each exact executable deck, ngspice log and settings.
The rawfiles remain locally for diagnosis. D29 includes the twelve voice sections
and KLM-128's modulation VCA, whose R22 loads EG1's J15 distribution branch.
J15 has no normal contact. Noise, sample-and-hold and wheel are unconnected
and are excluded. The headphones' R42 and R47 loads are present.

The full-note cost is 6.773146 percent above the prior rounded 300 CPU s/s.
The output RMS envelope includes the two nearby VCOs' relative phase; its
rise is not a measurement of an envelope capacitor. The
[D31 note report](../work/convergence-d31-note/README.md) records the comparison.

## Historical twelve-section voice timing

These measurements retain the earlier twelve-section D23 note. The current
whole voice uses D28's 20 ms previous-note hold and measures settling only
after its 10 us release. D29 includes only its thirteen connected sections.
With D30's Norton-form photocoupler state, the moved gate reaches 25.010 ms
and C6 is 4.193 V at 20 ms. The light-node singular-matrix warning is gone,
but failed gmin and source stepping still fail the gate. A replacement
note has not been measured. See the
[Norton follow-up report](../work/convergence-d30-norton/README.md) for bounded evidence.

These are first-run measurements, at ngspice's default tolerances with Gear order 2
and a 2 us maximum step, at 25 degrees Celsius. The operating point has no .ic
or UIC. Each run uses plugin-kit-spice's four slots and shared timing lock.

The machine is the Linux workstation, AMD Ryzen 7 7800X3D 8-Core Processor. The simulator is ngspice-47.

| Simulated seconds | Analysis CPU seconds | CPU seconds per simulated second | Accepted points | Saved steps | CPU limit seconds |
|---|---|---|---|---|---|
| 0.005 | 1.1448 | 228.96 | 2987.0 | 2986 | 120 |
| 0.05 | 16.0682 | 321.364 | 35633.0 | 35632 | 120 |
| 1.550004 | 462.433 | 298.3431010500618 | 1063686.0 | 1063685 | 2023 |

For the 0.005 s run, uptime before was `01:56:01 up 6 days, 12:39,  5 users,  load average: 4.00, 5.37, 6.53`; uptime after was `01:56:02 up 6 days, 12:39,  5 users,  load average: 4.00, 5.37, 6.53`.
The smallest saved step was 6.367783036975716e-11 s at 0.003981452508860893 s. The wall time, including slot waits
and parsing, was 1.1602600889999999 s.


For the 0.05 s run, uptime before was `01:56:02 up 6 days, 12:39,  5 users,  load average: 4.00, 5.37, 6.53`; uptime after was `01:56:18 up 6 days, 12:39,  5 users,  load average: 5.46, 5.61, 6.59`.
The smallest saved step was 6.7999147979058705e-12 s at 0.029188909247097994 s. The wall time, including slot waits
and parsing, was 16.115342043 s.


For the 1.550004 s run, uptime before was `01:56:18 up 6 days, 12:39,  5 users,  load average: 5.46, 5.61, 6.59`; uptime after was `02:04:02 up 6 days, 12:47,  5 users,  load average: 5.84, 5.83, 6.40`.
The smallest saved step was 1.5332179970073412e-12 s at 1.1673244618927616 s. The wall time, including slot waits
and parsing, was 463.513077559 s.


D23 starts the operating point with the note's key held, releasing it from
10 to 20 us. VCO1 and VCO2 meet their ten-cycle 0.1 percent period limits
at 0.0237510530720433 s and 0.022132008123936137 s. EG1 and EG2 complete their 10 ms settling confirmations
at 0.0426874032548887 s and 0.030418859662805733 s. The key is pressed at 0.050004 s and held for 0.5 s.


Output pitch is 551.2860794732068 Hz by normalised autocorrelation. VCO1 and VCO2
are 551.891886657215 Hz and 551.1176600998825 Hz. Output attack from 10 to 90 percent is 0.005009095404474709 s,
decay toward sustain is 0.05681326226672906 s, and release from 90 to 10 percent is 0.0019397975690421676 s.
The 60 dB release cutoff is 0.012329333333333303 s after key-off, using one-period centred
RMS with 0.0018125 s resolution. The WAV lasts 0.5623333333333334 s. This is shorter than the
simulated duration because the full tail verifies that the cutoff stays
below its threshold. The processing rate uses simulated duration.


The command ended with status complete. The full note and audio measurements completed.


The output directory retains each exact executable deck, ngspice log and settings.
The rawfiles remain locally for diagnosis. KLM-128's noise, sample-and-hold,
modulation VCA and wheel are pending transcription; the other twelve sections
join as wired. The absent modulation VCA omits its EG1 control-branch load.
The headphones' R42 and R47 loads are present.

D23 computes the operating point with key 24 held and releases it from
10 to 20 us. Both VCOs then oscillate without kicks. Their ten-cycle
conditions are met at 23.751 ms and 22.132 ms. All EG1 and EG2 outputs
settle at 32.687 ms and 20.419 ms, and their 10 ms confirmations finish at
42.687 ms and 30.419 ms. The measured note starts at 50.004 ms.
The full run independently confirms the same conditions before that press.
Every oscillator window must stay within 0.1 percent of its mean period
and between consecutive cycles. Every envelope output must remain within
0.1 percent of its released excursion, with a 1 uV floor, about its
measured final plateau for 10 ms. Nonzero released plateaus are retained.

The full run's 298.343 CPU seconds per simulated second measures the
oscillating voice, including release and its final quiet output. It simulates
1.550004 s, including 0.5 s of key hold and 1 s after release, so that the
first sustained fall of 60 dB can be located. The WAV ends at 0.562333 s,
12.329 ms after key-off. Dividing all 462.433 CPU seconds by that shorter
export would give 822.347 CPU seconds per exported second; that includes
the extra tail verification and is not the simulation's processing rate.

The output note is about 551.286 Hz; its two VCOs are 551.892 and
551.118 Hz. Output attack is 5.009 ms, decay toward sustain 56.813 ms,
release from 90 to 10 percent 1.940 ms, and release to 60 dB 12.329 ms.
The output envelope's resolution is one carrier period, 1.8125 ms.
The archive's trims intended 523.251 Hz for this key; they are not
recalibrated for these models. The pitch error is about +90.36 cents.
Exact definitions and positions are in `../work/voice/README.md` and
`../work/voice/note.json`. All 61 workspace tests pass with ngspice required
in debug, including the ten-cycle and envelope-settling checks.

The earlier silent-start timings and failure are retained in
`../work/voice-unpressed/`. No solver tolerance or section part was changed.
