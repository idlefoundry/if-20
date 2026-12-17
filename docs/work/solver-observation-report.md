# Solver observation at parent 2c795b4

Exactly two research transients ran on the Linux workstation through scripts/ngspice.sh.
The unmodified baseline and logging twin both match all 680 stock times,
29 voltage vectors, initialization, failure text and nine checked counters.
Both remain failures at 0.578051902811 ms against the unchanged 0.3 s request.
The approved cache and installed simulator remain untouched; nothing was installed.
Builds and runs used nice 19, idle I/O, four build jobs and the existing slots/lock.
Archive/source, compiler, configuration, executable and library hashes are retained.

Established: the final loss of the 2 us step begins with truncation, not Newton.
At attempted 566.916318060 us, after accepting 564.916318060 us, IC23.c/Cout
controls the Gear order 2 bound of 1.764688309 us, below the 1.8 us boundary.
IC23.c is EG2's CD4069 CMOS inverter, with the unchanged 3 pF output capacitor.
Earlier ordinary startup rejection is recorded separately, beginning at 0.476404 us.

The first Newton rejection attempts 578.052013324 us with a 5.574129299 ns step.
Its second iteration first flags IC22's dp9lo clamp limiter, followed by other
IC22 clamps/MOS1 flags and recurring eg2_shared/eg2_sustain_top node failures.
Iteration 101 returns E_ITERLIM; subsequent contractions precede JFET cancellation.
Q17 flags none of those 101 iterations; its gate/drain prediction errors stay
below 0.022776 and 0.015400 times their unchanged thresholds.
The final Q17 trouble label is therefore not the initiating rejection.

Unproved: the underlying CMOS/model mechanism and a justified correction.
Individual MOS1 limiter/current thresholds and charge maps were not captured;
generic type/count/last-device records cannot identify every internal MOS1 flag.
No correction, extra transient, reference pass or audio was made or proposed as justified.
The lead reviews the established rejection path and this remaining limit separately.

Evidence: solver-observation-evidence/ holds protocols, patch, identity gates,
observation.json, trace excerpts, interpretation, provenance and verification logs.
Full builds, logs, native plots and the immutable two-run ledger remain under
~/.cache/ms20-solver-observation on the Linux workstation; result-index.json hashes them.
Baseline child CPU/wall: 0.937176/0.945505 s; logging: 11.380021/11.747393 s.
Stock debug fmt, all-target Clippy and workspace tests pass: 168 passed,
one existing ignored, exactly the three authorised exclusions. All 14 script tests pass.
Commits 741ac4b, 20f95e4 and 5934057 precede the logging run; the final
handoff commit retains the diagnosis and final script/integrity verification.
