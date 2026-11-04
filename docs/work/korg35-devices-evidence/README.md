# Korg35 device and filter evidence

All files in this directory were made on omarchy, using ngspice 47 at nice 19
and idle I/O priority through the kit's four shared slots and timing lock.
No source PDF or rendered crop is committed. The owner supplied the PDFs;
main's D48 manifest already records them. SHA-256s checked before reading are
84167aadf44bb3dbad0b53134422c399125c30875db37e3e2c875b047a845010 for 2SC1623.pdf,
4480cde80eba30b1ed2a1c0ca1ae71ecc802996d3cc9ad0b410132a2d9cee40b for 2SA812.pdf,
and 300d4047bf3b78b0f2ea6024c49a824e9710a66aa80dd351d36cc182ec0fd77b for 2SK94-NEC.pdf.

NEC TC-1481C pages 1 to 4 and D17119EJ2V0DS00 pages 1 to 3 were read in
crops no larger than 1000 by 800 pixels. NEC's 2SK94 printed pages 441 to
443 were also inspected. Its total channel-resistance curve does not identify
separate contact resistances. D48 therefore applies D32's GS 1 ohm contacts.
The proposed L5/M5 choices include the sheets' nominal hFE 200. Neither the
Korg35 drawing nor the sheets identify the rank Korg selected.

At 25 C, VT is 25.6926 mV. IS follows IC divided by the Early factor and
exp(VBE / VT), including the finite terminal drops. BF follows nominal hFE
with the Early and high-injection corrections. NPN VAF about 44 V follows
IC / hoe minus VCE, using the page 3 graph's hoe about 20 uS at hfe 200;
PNP VAF 29.7 V uses the page 3 stated hoe 28 uS at IE 1 mA. IKF 0.3 A and
0.2 A reproduce the respective page 2 gain rolloff. The tests use independent
curve-reading intervals, not targets calculated from model fields.

With GS junction potential 0.75 V and grading 0.33, CJC is Cob multiplied
by (1 + reverse voltage / 0.75 V) to the power 0.33. NPN CJE follows Cib
about 20 pF at VEB 0.1 V. PNP CJE remains GS because no input-charge curve
is supplied. TF is solved with depletion charge present, using the unity
short-circuit common-emitter current-gain crossing at exact IE 10 mA and
VCE magnitude 6 V. The emitter current fixture returns the collector supply
to ground, independently of its emitter-referenced voltage servo.

Saturation constrains combinations of resistances and reverse beta, rather
than identifying them separately. With GS BR 4 and RE 0.3 ohm, NPN RB
7.5 ohm and RC 0.73 ohm reproduce the two sheet saturation voltages. PNP
RC 1 ohm reproduces VCE(sat); its RB 7.5 ohm also falls in the VBE(sat)
curve interval, but remains GS. Reverse beta is checked at 0.4 V forward
collector-base bias, limiting the Early-effect correction, with its original
2 percent GS budget. No BJT avalanche or temperature law is qualified.

The 2SK94's original junction values and the added contacts measure Ciss
12.923591 pF and Crss 2.715646 pF at the unchanged qualification bias.
The feedback-capacitance miss has an identified cause: finite source contact
resistance feeds the gate charge through transconductance. Increasing CGS
by 1 pF changes these terminal figures by 0.944312 and 0.008458 pF;
increasing CGD by 1 pF changes them by 0.302856 and 0.302854 pF.
Solving this two by two system for the unchanged 13 pF and 2.6 pF targets
gives CGS about 11.11283 pF and CGD 8.27463 pF. No test tolerance changes.
VTO, BETA, LAMBDA, PB and gate IS remain unchanged.

`netlists-before.json` was captured by a temporary example compiled against
w/block-chain commit 48ac382 before any model edit. Its named regression
covers every section's element text and every other library definition;
only IC9 and IC10 instantiate the three changed models. Unused definitions
are still emitted in each common library, which is why those three unused
lines also differ in otherwise unaffected decks.
