# Detailed findings

Labels: DRAWN (service drawing or parts list), DS (cached proxy sheet figure),
INFERRED (topology from package convention), GS (generic numerical assumption),
CODE (established by reading code or the cached ngspice 47 source), OBSERVED (retained
D67 trace, iterates of attempts unless stated). Proxy sheets are TI CD4007UB and
CD4069UB; the parts list (page 11) prints MC-14007 x2 and MC-14069B x2.

## 1. Wiring against the drawing (page 4) and proxy pinouts: no defect found

| Item | Drawing | Code |
|---|---|---|
| IC22 pins 1, 2, 13 | tied to + (printed 1, 2, 13 beside the + box) | `eg2.rs:164-165,176` |
| IC22 pin 14 | not drawn; INFERRED +15 V (P substrate must be highest); no assumption row, unlike A23 for IC23 | `eg2.rs:177` |
| IC22 pin 7 | release source to ground, printed 7 | `eg2.rs:170` |
| P (10/11/12) | source 11 from VR33 (check point 37), gate 10, drain 12 | `models.rs:169` Mp3 p12 g3 p11 vp |
| N (10/9/12) | drain 12, gate on the pin 10 line, source 9 | `models.rs:169` Mn3 p12 g3 p9 vn |
| N (3/4/5) | drain 5 joined to 9, source 4 to R178 1K, gate 3 | `models.rs:168` Mn2 p5 g2 p4 vn |
| N (6/7/8) | drain 8 through release VR31 1MA to pin 12, gate 6 | `models.rs:167` Mn1 p8 g1 vn vn |
| Gate 6 | 600 dpi trace: down and right to the R188 end, IC23 output 6 (`hold_logic`) | `eg2.rs:169` |
| Gate 3 | IC23 output 8, C41 lower plate, D26 cathode (`decay_gate`) | `eg2.rs:166` |
| Bulks | proxy functional diagram: all P to 14, all N to 7 | `models.rs:167-169` |
| IC23 | 1->2, 9 printed (pin 3, T13)->4, 5->6, 9->8, 11->10, 13->12; CD4069UB pinout agrees | `eg2.rs:36-72` |
| D28, D29, D30 | cathodes at trigger pulse, pin 12, IC23 pin 2 respectively | `eg2.rs:85-92` |
| Sustain | R169 + to node 40; R168 2.7K in parallel with VR31 10KB; wiper 39 to VR32 and R171 | `eg2.rs:113-145` |

The model's transistor names differ from the sheet's pair numbers: `x_eg2_ic22.mn2` is
the decay channel (pins 5/4), `mn3` the attack-pair N (12/9), `mn1` release (8/7);
`dp9lo` is the lower clamp on pin 9, that is `eg2_shared`. R169 was not reopened (D35).

## 2. Electrical justification of the cards

- Pad clamps on pins 1, 2, 4, 5, 8, 9, 11, 12, 13 (`models.rs:173-180`): topology DS.
  CD4007UB figure 1 shows an output network on exactly those terminals, R2 15 to 30 ohm
  with D2 to VDD and distributed D1 to VSS, plus each diffusion's own junction. The card
  omits R2 (diode RS 10 ohm instead) and the MOS1 junctions duplicate D1/D2: GS.
- Input network (`models.rs:123-126`): R1 1 kOhm is DS-bounded (1 to 5 kOhm). The sheets
  draw clamps on both sides of R1 (CD4007) or an upper clamp on both sides (CD4069UB
  figure 10); the card clamps the pin side only: a minor GS simplification.
- Cin 10 pF: DS typical for both proxies. Cout 3 pF (inverters only; the 4007 array has
  none): GS. CD4069UB figures 8 and 21 do not isolate it: their zero-load intercepts
  (about 13 and 21 ns at 15 V) include the 20 ns input edge.
- VTO 1.5 V, LAMBDA 0.01: GS. KP 0.36 mA/V2: DS at one point (6.8 mA at 1.5 V from the
  rail, VGS 15). Offline arithmetic against CD4069UB figure 4 (typical sink, read to
  about 1 mA): VGS 15 saturation card 32.8 mA, figure about 27 mA; VGS 10 card 13.0,
  figure about 14 mA; VGS 5 card 2.2, figure about 4.5 mA. The square law therefore
  departs from the typical curve away from its anchor, most at low gate drive.
- GAMMA 0 and CJ 0 are ngspice defaults (`mos1set.c:57-58,81-82`), not stated in
  `components.md`: no body effect, and no junction charge; pad diodes CJO 0
  (`models.rs:144`). Intrinsic Meyer charge is at most 0.35 fF (W, L 1 um, TOX 100 nm).
- Named tests (`devices.rs:1140-1226`) wire only the pin 6 pair, sources at the rails,
  drains 8 and 13 joined. They check VIL/VIH endpoints with a 200 kOhm load, unloaded
  rails, Cin at 1 MHz, drive at 1.5 V from the rail and that the input clamps conduct at
  16 V and -1 V. They do not exercise the transfer region's gain, low gate drive, a
  source away from its rail, the 5/9 series stack, any pad clamp, cutoff conduction,
  junction charge or Cout. I did not run them.

## 3. Observed regime (OBSERVED iterates, approximating the accepted path)

`hold_logic` (IC23.c output) rises 1.226 V at 568.598 us to 5.870 V at 577.357 us while
`hold_first_drive` is near 9 V: IC23.b and IC23.c are both in their transfer region for
about 9 us, accelerating, which is consistent with the R188/R190 positive-feedback loop. `decay_gate` then
falls from 13.41 V (577.375 us) to 6.42 V (577.508 us). The first `eg2_shared` record
follows at 577.518 us near 4.5 to 4.8 V. `eg2_shared` gives 1,280 of the transient
node-convergence records, with iterates from -86.76 V to 16.35 V; `eg2_sustain_top`
iterates stay at 4.9276 V. `eg2_vca` (accepted) rises 0.0074 to 0.5315 V, an attack in
progress. `attack_gate` and `decay_source` accepted values are not saved.

CODE: `eg2_shared` connects only to IC22 pins 5 and 9 (`eg2.rs:168,172`). In cutoff,
MOS1 sets gds and gm to zero (`mos1load.c:493-500`); reverse junctions and diodes then
contribute only gmin, default 1e-12 S (`mos1load.c:430-446`, `dioload.c:512-519`,
`cktinit.c:47`), six such terms here. If both adjoining channels are cut off, the node
has about 6e-12 S and under 1 fF. Whether N on pins 12/9 was cut off is not recorded.

## 4. Hypothesis, not a fix

H1: the D68 Newton failure begins when the decay channel approaches cutoff and leaves
`eg2_shared` with neither conduction nor charge in the card. Real pins 5 and 9 carry
junction capacitance (figure 1's diffusions) and a board trace, but no cached source
gives a value. Falsifiable without a long run, if the lead authorizes one short isolated check: the
card's IC22 stack at an operating point with gate 3 at 6.4 V, gate 10 at 0 V (the
assumed attack state), pin 4 near 4.9 V and pin 12 at 0.53 V should show under 1e-9 S
and under 0.1 pF at pins 5/9 by 1 MHz admittance; otherwise H1 is false. A junction
value for a correction needs a source (an MC14007 sheet or comparable); none is cached.
