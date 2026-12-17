# Excluded partial factory fixture and spectral period

These runs matched factory 7-4's filter cutoffs and low-pass peak, but retained
the plain voice's other panel settings. The final study uses the complete existing
`calibrate::panel(Procedure::LowPass)` fixture, including pulse and square selections,
MG controls at 0 and volume at 10. The parts, cards, trims and note timing are unchanged.

L3h's reported spectral frequency of 779.600416 Hz is invalid: its native `lp_out`
trace has zero rising midrange crossings over 130.014 to 185.014 ms. It is a slow
drift, not self-oscillation. The spectral helper resolved leakage as a line.
The final self-oscillation measure requires the existing calibration guard's
twenty native steady cycles at `lp_out`; a named regression test rejects drift.
No period, harmonic or residual from this fixture is used in selection.

L3q was deliberately terminated by exact PID 277373 after reading its command line
in a separate command. Other L3q cases finished normally and their identical
decks are reused. This cancellation is not a collapse or a convergence result.

| Rung | Original status | Child CPU s | Exit status |
| --- | --- | --- | --- |
| L3 | collapse | 1.300 | 0 |
| L3h | complete | 268.520 | 0 |
| L3q | simulator-failure | 54.884 | 143 |

Excluded child CPU cost is 324.704 s on the Linux workstation.
