# Typed voice timing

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
are 551.9373145952993 Hz and 551.1694008617958 Hz. Output attack from 10 to 90 percent is 0.425510202350915 s,
decay toward sustain is null s, and release from 90 to 10 percent is 0.0018652963233063424 s.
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
