# Candidate 1, frozen before its device matrix

The baseline matrix at f2d64da completed all six decks. Its raw input loading is
9.961359 pF, beyond the MC maximum of 7.5 pF; 5 V near-rail drive is 0.477101 mA,
below the 0.51 mA minimum. Typical drive, transfer and switching targets also
miss. Full measurements and hashes are in cmos-qualification-evidence/baseline.json.
The frozen stack reproduces D72: 6.000033803e-12 S and zero signed capacitance.

Choose only Cin and KP from the new electrical evidence. Cin becomes the stated
5.0 pF typical. Holding the generic VTO 1.5 V and LAMBDA 0.01 unchanged, the
LEVEL 1 linear-region law at VGS 15 V and VDS 1.5 V gives
I = KP * ((15 - 1.5) * 1.5 - 1.5 squared / 2) * (1 + 0.01 * 1.5).
The factor is 19.411875 V squared, so KP is 0.0005151485881709005 A/V squared
for MC14007 (10 mA), and 0.00045333075759039254 for MC14069 (8.8 mA).
These are conditional effective parameters, not independently identified die KP.
Symmetric source/sink drive is retained because the near-rail table is symmetric.
No geometry, capacitor, diode, body parameter, VTO or LAMBDA is fitted.

Offline predictions already show the law's limit: at 5/10 V near-rail points,
MC14007 gives 0.682716/2.135613 mA against 1.0/2.5 mA; MC14069 gives
0.600790/1.879339 mA against 0.88/2.25 mA. Candidate failure is expected;
the run quantifies the supported improvement and remaining qualification gap.
A second candidate is not justified by these data without selecting additional
generic parameters. Do not optimize against switching or joined convergence.

Run exactly the unchanged six-deck protocol at 5, 10 and 15 V, with its OP, AC,
DC and 50 pF transient analyses and the frozen pins 5/9 stack. All source gates,
precision intervals and conditions are unchanged. Baseline remains a TI proxy;
its tests are unchanged. Candidate cards are separate typed constants and are
absent from the default library and every circuit instance. No joined choice or
deck change is committed because all source gates must first pass. Any remaining
qualification miss ends this task; zero joined cases may run in that event.

Junction/body charge remains unidentified. Cin does not constrain it, and neither
the loaded switching intercept nor a desire for convergence licenses a value.
The retained output pad clamps, input network, Cout 3 pF and zero junction charge
remain explicit generic assumptions. This candidate cannot qualify vintage die,
the factory calibration, patch fingerprints or a reference note.
