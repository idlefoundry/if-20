# Offline CMOS source/model review at parent 74aeb60

Conclusion: no quantitatively qualified replacement follows from the cached sources. D74 stands.
Typical targets exceed the source precision; the sheets do not quantify pin 5/9 charge.
Findings (citations, equations and calculations: cmos-model-review-evidence/findings.md):
1. All four sheets match the manifest; relevant pages were read whole. Hard limits, conditions,
   polarities and the array topology (MC14007 figure 2 equals models.rs) are read correctly.
   The protocol omitted MC14007 figures 3 and 4; from the PDF's vector data their typical curves
   differ from the typical table by -24 to +30 percent at the table's own points.
2. Typicals are "an indication", rounded formula values (MC14069 5 V edge 100.5, printed 100) and
   exact 0.45/0.55 VDD fractions. Printed-precision intervals are our choice, not source precision.
3. Sink and source are unequal on the sheet (figures; 5 V rise 90 against fall 75 ns). Identical
   N and P make rise equal fall, so the card can never pass both 5 V typical timing gates.
4. The lead's restricted-law bound is exact (11.1328 against 11.0526 and 10.1143) but excludes
   MOS1's own RS/RD: thresholds 0 to 2.5 V with 13 to 93 ohm all fit the three MC14007 drive
   typicals. A fit, not identification.
5. No N/P pair from those families meets the typical 10 and 15 V transfer gates (zero of 23.7
   million midpoint-beta pairs, fixed lambda and finite grid); this is not a general MOS1 proof.
   TI typicals also show weaker scaling; ratios of separate minima cannot constrain one device.
6. D72's 6.000033803e-12 S is six simulator gmin terms (cached mos1load.c 430-446), not leakage.
   Cin belongs to gate inputs, not pins 5/9. Switching intercepts and dynamic current imply 10 to
   147 pF that vary with direction and supply: no pad capacitor follows.
7. At D72's frozen bias IC22's sources sit about 3.3, 0.5 and 7.2 V off their bulk rails, so the
   card's GAMMA 0 leaves that regime unqualified; its effect size is not established.
Supported qualitatively: terminal junctions, body effect and unequal N/P behaviour. Their values
are not identified; D74's conditional KP/Cin fit is not a qualified full-card replacement.

Next path: bench-characterize two or three real MC14007 packages (Motorola-era date codes
preferred; a current ON part recorded separately). Minimum: (a) pins 5 and 9 capacitance against
0 to 15 V reverse bias to pin 7, pin 14 at 15 V, channels off, 1 MHz, with a gate pin as Cin check
and leakage at 15 V; (b) drain current against gate voltage at 0.1 V drain for the 3/4/5 and
10/9/12 N devices at source-body bias 0, 2.5 and 5 V; (c) sink/source curves at gate 5, 10, 15 V
for one N and one P. Acceptance before a candidate: parameters from (a) to (c) predict held-out
data within unit spread (hard limits, one measured 50 pF edge, one bench transient of the isolated
IC22 stack with pins 5/9 floating). Then a new brief for candidate and joined run, with deck-
difference proof; a collapse still stops it. Without measurements the card stays generic.
Proposed policy (owner/lead, prospective only): measured data with their spread become targets,
hard limits stay gates, sheet typicals are reported. D74 and candidate 1 stay failed, unrescored.
Verification: 9 offline tests pass, two reproducing retained native values; git diff --check clean.
Not inspected: ngspice MOS2/MOS3/BSIM, other vendors' sheets, real devices, temperature data.
