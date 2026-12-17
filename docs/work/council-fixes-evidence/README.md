# Council pulse study, 2026-11-09

All six runs completed on the Linux workstation with ngspice 47, at nice 19 and idle I/O
priority through `plugin-kit-spice`'s slots and shared timing lock. The invocation
was `cargo run -p ms20-lab --example council_pulse --
~/.cache/ms20-council-pulse-20261109`, with offline Cargo,
`CARGO_BUILD_JOBS=4`, `CARGO_TARGET_DIR=~/.cache/ms20-target-council-fixes` and
`TMPDIR=~/.cache/ms20-council-tmp`, wrapped in `nice -n 19 ionice -c3`.
The driver refuses an existing output directory, a missing/wrong simulator,
incomplete/nonfinite vectors, invalid logs and an unbriefed case.

The circuit is the existing isolated pitch bench, DC CV 4 V, zero exponential
control, 8 feet on VCO 2 and the factory trims. VCO 1's reference uses its
unchanged default range (8 feet). Each oscillator and mixer runs separately
with its active mixer wiper at electrical 0.5 and the other at zero; these
are electrical positions, not A28-converted dial marks. Every case keeps
R70 100 kΩ and R69 22 kΩ. There is one continuous 600 ms transient per case,
Gear order 2 and a 1 us maximum step. Measurements cover the retained native
590 to 600 ms window after the existing 1 ms operating-point settling and
small fixture kick. No `.ic`, UIC, modified trim or additional experiment.

The initial three cases retain ngspice's default tolerances. The tight case
changes only CHGTOL to 1e-18 and TRTOL to 1, exactly as briefed from D118.
The combination applies those settings, the named sheet variants and a true
zero-volt short replacing the assumed timing resistance. It does not change
the drawn C11. The named variants and their incomplete identifiability are
documented in `../../circuit/components.md`; no default card changes.

| Case | Saw peak, V | Saw peak-to-peak, V | Peak minus threshold, mV | Mixer pulse RMS, mV | Level against VCO 1 saw, dB | Comparator minimum, V |
| --- | --- | --- | --- | --- | --- | --- |
| As now | 2.748880 | 5.427192 | 42.880 | 8.053 | -30.901 | 9.736 |
| Sheet reset variants | 2.773651 | 5.454414 | 67.651 | 15.795 | -25.050 | 3.255 |
| Timing resistance 0 Ω | 2.781226 | 5.469374 | 75.226 | 24.544 | -21.222 | 0.972 |
| CHGTOL 1e-18, TRTOL 1 | 2.750875 | 5.425691 | 44.875 | 9.174 | -29.769 | 9.321 |
| Combination | 2.763083 | 5.449319 | 57.083 | 17.215 | -24.302 | 6.318 |

The measured loaded threshold is 2.706000 V in all cases; the ideal divider
alone is 2.704918 V (the 4558 input bias adds the difference). VCO 1's mixer
saw RMS is 0.282513030 V. RMS is DC removed, integrated exactly over each
native linear segment; it includes all harmonics. Pulse duty is measured
below comparator zero, with interpolated crossings. It is zero in every row:
**none of these changes makes a complete bipolar pulse appear.** Removing
the assumed resistance increases the pulse level most in this fixture, but
the comparator still stays positive. The combination is not additive. The
lead and owner decide any following change; this study qualifies no setting.

`pulse-results.json` retains machine, version, metrics, wall time and deck,
raw and log hashes. Each directory contains the actual executable deck and
log; raw files remain in the named machine cache above. `deck_sha256` hashes
the input body before the runner appends its control block; the retained
executable includes that block and has its own SHA-256.
`pulse_study_rejects_missing_or_wrong_simulators_and_retains_exact_deck_identity`
checks tool refusal and matches every retained body, executable and log. Empty `statistics` means the runner did not
request rusage; no CPU-time claim is made. No listening WAV was generated.
