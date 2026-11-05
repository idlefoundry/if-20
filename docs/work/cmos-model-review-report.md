# Offline CMOS source/model review at parent 74aeb60

Conclusion: the cached sources cannot justify any channel or terminal-charge correction.
D74's failure is real under its frozen protocol, but its typical targets are not a physically
consistent description of one device, and the charge question is not answerable from data sheets.
Next is one real-device measurement (below); no candidate or joined run before it.

Findings (details, page citations and calculations in cmos-model-review-evidence/findings.md):
1. All four sheets match their manifest hashes; relevant pages were read whole. Hard limits,
   pin topology (MC14007 figure 2 equals models.rs), test conditions and polarities are read
   correctly. The protocol omitted MC14007 figures 3 and 4: read from the PDF's own vector data,
   the typical curves differ from the typical table by -24 to +30 percent at the table's points.
2. Typicals are "an indication", rounded formula values (MC14069 5 V edge 100.5 printed 100) and
   exact 0.45/0.55 VDD fractions. Printed-precision intervals are our choice, not source precision.
3. The sheet shows sink and source unequal (figures; rise 90 against fall 75 ns). A card with
   identical N and P makes rise equal fall, so it can never pass both 5 V typical timing gates.
4. The lead's restricted-law bound is verified exactly (11.1328 against 11.0526 and 10.1143).
   It does not cover MOS1's own RS/RD: with series resistance, thresholds 0 to 2.5 V with
   13 to 93 ohm all fit the three MC14007 drive typicals. That is a fit, not identification.
5. No N/P pair from those families also meets the typical 10 and 15 V transfer gates (zero of
   about 23.7 million pairs). Drive and transfer typicals are jointly unattainable by MOS1 with
   rail-referenced sources; ON minima and TI typicals show the same sub-square scaling.
6. D72's 6.000033803e-12 S is six simulator gmin terms (cached mos1load.c 430-446), not device
   leakage. Cin belongs to gate inputs, not to pins 5/9. Switching intercepts and dynamic current
   imply 10 to 147 pF "capacitances" varying with direction and supply: neither is a pad capacitor.
7. IC22 runs with sources off their bulk rails (about 3.3, 0.5 and 7.2 V at D72's frozen bias);
   the card's GAMMA 0 is therefore material, and no cached source constrains body effect at all.

Supported: existence of a pins 5/9 junction to VSS and of body effect; N/P asymmetry. Unsupported:
any value for junction charge, GAMMA, RS/RD or a new KP/VTO; any protection change on pins 5/9.

Next path: bench-characterize real MC14007 packages, at least two units and ideally three,
Motorola-era date codes preferred, a current ON part recorded separately. Minimum set:
(a) pins 5 and 9 capacitance-voltage to pin 7 at 0 to 15 V reverse bias, pin 14 at 15 V,
channels off, 1 MHz, plus a gate pin as a Cin cross-check, and leakage at 15 V;
(b) drain current against gate voltage at 0.1 V drain for the pins 3/4/5 and 10/9/12 N devices with
source-body bias 0, 2.5 and 5 V (threshold and body effect); (c) source/sink curves at gate 5,
10 and 15 V for one N and one P, to settle series resistance against mobility law and asymmetry.
Acceptance before any candidate: parameters from (a) to (c) predict held-out data within the
measured unit spread (sheet hard limits, a measured 50 pF switching edge, and one bench transient
of the isolated IC22 stack with pins 5/9 floating); only then a new brief for a candidate and a
joined run, with deck-difference proof, collapse still stopping it. Without such measurements the
card stays generic with this limit recorded.

Proposed policy (owner/lead decision, prospective only): measured-unit data become the
reproduction targets with their measured spread; hard limits stay gates; sheet typicals are
reported comparisons. D74's verdict and candidate 1 stay failed and are not re-scored.

Verification: 9 offline tests pass, two reproducing retained native values. git diff --check clean.
Not inspected: ngspice MOS2/MOS3/BSIM laws, other vendors' sheets, real devices, temperature data.
