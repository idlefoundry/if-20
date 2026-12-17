# Joined startup audit at parent 2c333ad

The single authorised diagnostic reproduced D62's collapse at 0.578051903 ms.
Protocol and runner commit 8ba4ae8 preceded it; no further diagnostic ran.
All 680 accepted times and 29 original voltage vectors are bit identical.
Only the specified save line differs; the electrical deck and solver are unchanged.
The 431-column partial raw is finite but incomplete; process status 0 is not a pass.
There are 325 rejected points and 505 iterations for the logged last timepoint.

Established: Q17 is already deep in inverse cutoff, with zero channel gm/gds.
It entered cutoff near 2.4 us, rather than switching at the collapse.
Q18 and keyboard J23 retain their channel regions near the failure.
No Schmitt reversal or key-source edge coincides with the collapse.
C6 remains near -0.382743 V; D28 preparation has not completed.
Tiny-step Q17 charge-current quantisation reaches 1.818989 pA and zero.
The source's Gear charge-product arithmetic explains that precision scale.

Inference: numerical cancellation can reinforce the tiny-step failure tail.
Unestablished: which device or rejection reason first caused step contraction.
Accepted states omit failed Newton iterates, limiter flags and current predictions.
The trouble label alone does not identify the initiating cause.
Successful whole L1 also starts through transient fallback and settles by 20 ms;
its circuit and solver differ. The earlier pitch failure is not a matched case.
The report proposes separately authorised rejected-iteration instrumentation,
including rejection reasons, order/coefficients, limiter flags and current errors.
No physical, startup or solver correction is justified or applied here.
Readiness, cuts, matched comparison, full-note and reference acceptance remain open.
No new audio, listening-page change, download or other checkout was made.

The evidence and source-line interpretation are in joined-startup-evidence/.
Native artifacts remain at ~/.cache/ms20-joined-startup/one-diagnostic on the Linux workstation.
Ngspice 47 ran through the shared wrapper at nice 19 under idle I/O.
Child CPU was 0.995314 s; wall time was 1.006337 s. Hashes and counters are retained.
Fmt, offline all-target Clippy and debug workspace tests pass: 168 passed,
one existing ignored and exactly the three authorised exclusions in checks.json.
All 19 example tests and 10 named Python audit tests pass.
Commits 8ba4ae8, 612cee7 and 4277d39 retain protocol, observation and diagnosis;
this final handoff commit retains verification and the evidence index.
