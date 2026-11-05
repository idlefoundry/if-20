# Frozen before the one qualification invocation

Use the unchanged CD4007 card extracted and hashed from D65's observed deck.
Freeze all package channel terminals and all three internal gates at the actual
accepted state 578.046439194340 us. Pins 5/9 share Vport, DC at that recorded
voltage with an AC 1 V small-signal phasor. All other bias sources have AC zero.
The ideal internal gate sources absorb the prior history-dependent input R/C
currents. This qualifies the local frozen-bias card, not a new operating trajectory.

Run stock ngspice 47 once via scripts/ngspice.sh, with one OP and one 1 MHz AC
analysis. No transient, alternate bias, sweep or retry. Require every frozen OP
voltage within 1 nV of its prescribed value and exactly one point per raw plot.
Require finite complete data and all requested device fields. Derive
Y = -I(Vport)/V(shared) and signed C = imag(Y)/(2*pi*1 MHz).
H1 is falsified if absolute conductance exceeds 1e-9 S or absolute C exceeds
0.1 pF; these are the review's falsification bounds, not reference accuracy limits.
No model correction or real-device capacitance value follows from H1 surviving.

Durable cache creation and allowance.json prevent a second invocation. Any
missing field, bias mismatch, numerical error or missing tool ends the case.
