The D23 held-key start finishes the note on the Linux workstation with ngspice 47.
Commit 5787d4b releases the held key from 10 to 20 us and enforces both
startup conditions. Commit 9d44c0a fixes the output's periodic pitch estimator.
Commit f70ad60 records readiness and distinguishes simulation from export.
The twelve typed sections and phones' two 4.7k loads remain as wired.
KLM-128's noise, sample-and-hold, modulation VCA and wheel are still pending;
the absent modulation VCA omits its load on EG1's J15 distribution branch.
No section part, model, protected record, other branch or remote changed.

VCO1 and VCO2 meet the ten-cycle 0.1 percent limit at 23.751 and 22.132 ms.
All EG1 outputs settle at 32.687 ms and confirm at 42.687 ms;
all EG2 outputs settle at 20.419 ms and confirm at 30.419 ms.
Settling is within 0.1 percent of the released excursion, with a 1 uV floor,
about the measured nonzero released plateau for 10 ms. No kicks are needed.
The full run confirms these times before key press at 50.004 ms.
The key is held 0.5 s; the WAV ends at 0.562333 s, after its 60 dB release.

The 5 ms and 50 ms runs take 1.1448 and 16.0682 CPU s, accepting 2987
and 35633 points. The full 1.550004 s takes 462.433 CPU s and 1063686 points,
or 298.343 CPU seconds per simulated second of the oscillating voice.
All use default tolerances, Gear order 2 and a 2 us maximum step;
prefix CPU caps are 120 s and the full cap is 2023 s. No simulator error occurs.
The smallest full-run step is 1.533 ps at 1.167324 s. Timing and uptime are retained.

Output pitch is about 551.286 Hz; VCO1 and VCO2 measure 551.892 and 551.118 Hz.
The archive intended 523.251 Hz, octave ratios and null, and 500 Hz filters
at cutoff 0.5 and peak 1. These isolated trims are not recalibrated here.
Extra mean crossings gave a spurious 949.359 Hz; autocorrelation fixes that
measurement using the saved trace, leaving both WAVs byte-identical.
Output attack from 10 to 90 percent is 5.009 ms; decay toward sustain is
56.813 ms. Release from 90 to 10 percent is 1.940 ms and to 60 dB is 12.329 ms.
These output timings have 1.8125 ms resolution, one carrier period.
Sustained RMS is 4.414 percent of the onset peak despite SUSTAIN at 1.
The raw and listening WAVs are 96 kHz 32-bit float, 1.0 = 1 V, without normalisation.
The listening copy removes DC and adds 5 ms fades. JSON lists every setting.

All 61 workspace tests, formatting and workspace Clippy pass in debug
with ngspice required and warnings denied. Nine voice tests enforce joining,
invalid data, the missing tool, D23, WAV format and known pitch/envelope signals.
The earlier unpressed-key failure is retained in voice-unpressed/.
