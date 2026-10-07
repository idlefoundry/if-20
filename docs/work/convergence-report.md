Main was merged into w/convergence at b158e24, including D32's revised 2SK30A cards.
Seven new bounded transients ran on omarchy with ngspice 47, nice 19 and ionice class 3.
Every run used the kit's shared slots and timing lock, with a 1200 CPU s bound.
The walk starts at L2; L0 and L1 would be rerun on these cards after L7 to avoid mixing revisions.
No CPU limit was reached, and no part, card, trim, rail, protected record, other branch or remote was edited.
The self-oscillation check remains pending factory 7-4 calibration; that circuit question was not investigated.

L2 and L3 complete 300 ms in all three cases and pass every pre-key start guard.
C6 at 20 ms is 4.193254589329 V for plain and driven, and 4.193254360736 V for bright.
L2 costs 214.000, 442.370 and 186.935 CPU s for plain, bright and driven; rejected fractions are 16.395, 19.593 and 16.270 percent.
L3 costs 251.879, 593.265 and 208.914 CPU s; rejected fractions are 15.608, 17.375 and 15.298 percent.
The fraction is rejected / (accepted + rejected), with a named test rejecting missing, NaN and invalid counts.
L2 driven reproduces the JFET worker's exact 450221 accepted and 87484 rejected points.
Plain and driven use dynamic gmin; bright uses the accepted transient operating-point fallback.
Both driven output periods report “unsteady or ambiguous output period”; these measure misses disqualify the rungs and the walk continues.
Their native VCO periods remain reported; output-period-dependent envelope, harmonic and residual measures are withheld.

L4 plain suffers an actual timestep collapse, the required stop condition.
The exact diagnostic is: doAnalyses: TRAN:  Timestep too small; time = 0.00242679, timestep = 2.5e-18: trouble with j2sk30ao-instance j_vco1_q5
The operating-point fallback completes after the three accepted homotopy warnings; the transient then fails.
Its last saved time is 2.426788080169 ms, before the 20 ms hold check or previous-key release.
It reports 1.806880 analysis CPU s, 1.813 child CPU s, 2099 accepted and 567 rejected points, a 21.268 percent fraction.
The minimum saved step is 0.232356669 ps and the final saved step is 1.616774111 ns, distinct from the attempted step in the error.
The process exits zero and prints the final batch marker; the log and short-coverage gates still reject it.
The hold voltage at 20 ms and start guards are unavailable for this short trace; its cause is not established.
No further simulation or remedy follows the collapse.

Retained-data readers compare completed plain and bright against L3 and retain both driven VCO periods against L3.
L2 misses the period targets in all three cases; plain and bright also miss harmonic and residual targets.
There is no completed three-case measure set, and L3's plain/bright self-comparisons provide no convergence proof.
The remaining L4 cases, L5 through L7, revised-card L0/L1 runs, half-step proof and trapezoidal cross-check are not started.
No reference or preview setting, speed-up or approved constant is claimed; note defaults remain provisional.
docs/circuit/convergence.md and docs/work/convergence-d32-study/README.md hold every cost, rejected fraction, available measure and exact failure.
Exact decks, logs, settings and native evidence are retained; rawfiles remain locally and are ignored.
All 103 required debug workspace tests pass with ngspice required, including nine convergence tests and 31 device tests.
Formatting and workspace Clippy pass; docs/work/convergence-d32-study/checks.md retains commands, named coverage and logs.
