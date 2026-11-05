# EG2 CMOS review at parent f973f39

Fresh cross-vendor review (Claude Opus 5.5), read-only, on omarchy. No simulator, build,
test run or download. All four cached sources and the cited ngspice 47 files rehash to
the manifest; the retained D67 trace and history match their recorded hashes. Details,
crops, arithmetic and line references: `eg2-cmos-review-evidence/`.

Result: no transcription or model defect is demonstrated. The wiring is faithful; the
rejecting path runs through regimes the cards were never qualified for.

Wiring (established). All fourteen IC22 pins, the six transistors' terminals and bulks,
IC23's pins with the T13 erratum, the rails, the sustain network, gate 6 to `hold_logic`,
gate 3 to `decay_gate` and the D28, D29 and D30 orientations agree with page 4 crops,
the parts list and the proxy pinouts (`eg2.rs:36-180`, `models.rs:158-180`). One gap,
low severity and off the path: IC22 pin 14 at +15 V is inferred, with no assumption row
like A23. Note for readers: the netlist's `mn2` is the decay channel (pins 5 and 4),
`mn3` the attack-pair N-channel (12 and 9), and `dp9lo` the lower clamp on `eg2_shared`.

Cards (classification). Pad clamps on the nine channel pins and the 1 kOhm input
resistor follow CD4007UB figure 1 (data sheet); its 15 to 30 ohm output resistor is
replaced by diode resistance. Cin 10 pF is data sheet; Cout 3 pF, VTO, LAMBDA, the
square law, zero junction charge, and GAMMA 0 (an unstated ngspice default) are generic.
KP matches its single 15 V anchor, but against CD4069UB figure 4 it gives about 2.2
instead of 4.5 mA at a gate drive of 5 V, and 32.8 instead of 27 mA at 15 V. The named
CMOS tests (`devices.rs:1140-1226`) cover only a rail-referenced pair's endpoints,
drive, Cin and input clamps; none touches the transfer region, the series stack, the pad
clamps, cutoff, junction charge or Cout. Proxy sheets are not MC14007 or MC14069B proof.

Regime (observed, Newton iterates). IC23.b and IC23.c sit in their transfer region for
about 9 us (`hold_logic` 1.2 to 5.9 V by 577.36 us); `decay_gate` then falls to 6.4 V by
577.51 us, and `eg2_shared` fails from 577.52 us, giving 1,280 of the transient
records, with iterates from -86.8 to 16.3 V. In the code, `eg2_shared` touches only pins
5 and 9; with both channels in cutoff it has six gmin terms (about 6e-12 S) and under
1 fF. Whether the attack-pair N-channel was cut off is not recorded.

Hypothesis, not a fix (medium priority): the failure begins when the decay channel
nears cutoff and leaves `eg2_shared` with neither conduction nor charge. The real node
has junction and board capacitance, but no cached source gives a value, so no correction
is justified. Next: if the lead approves, one short isolated operating-point and 1 MHz
admittance check of the IC22 stack at the observed levels (falsifies H1 if over 1e-9 S
or 0.1 pF at pins 5 and 9); an owner-approved MC14007/MC14069B sheet giving junction or
output capacitance, transfer curves and body effect; then one matched twin.

Not inspected: Motorola sheets (none cached), the alternate scan's pixels, `cd4011b.pdf`,
`logging.patch`, other evidence files and the baseline trace.
