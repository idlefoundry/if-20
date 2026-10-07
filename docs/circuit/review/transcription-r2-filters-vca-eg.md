# Review r2: KLM-127 OLD filters, main VCA, EG1, EG2, MG and Korg35 internals

Reviewer: independent, fresh context. Date 2026-10-07.

Sources read: service manual PDF page 4 (KLM-127 OLD PRODUCTION) rendered at 300 dpi
(4961 x 3509 px, file `r2/p-04.png`); the alternative scan's KLM-127 image (`alt-003`, native
2217 x 1618 px, coordinates below are native pixels of that image); parts list (PDF p.11),
block diagram (p.12), specifications (pp.2-3), adjustments (pp.13-14); KORG35.pdf p.3 rendered
at 300 dpi (14959 x 19117 px); the owner's manual p.3-4 for panel names. Transcription: the
packet copy of commit 2c66ae6 (`crates/ms20-lab/src/blocks/*.rs`, `voice.cir`,
`archive-transcription.md`). Unless stated otherwise every crop is `WxH+X+Y` on PDF page 4 at
300 dpi. A few crops were viewed enlarged; the coordinates are always of the source region.

Overall verdict: the topology, values, pinouts, polarities and normals of every block in my
section match the drawing, with one wiring omission at the voice level (the phones load on the
volume wiper), one wrong designator (C43 written as C45), one invented jack normal (J22) and a
set of traceability gaps in element names. I found no wrong value and no wrong node inside the
filter, VCA, EG1, EG2, MG or Korg35 subcircuits.

## 1. Findings, most serious first

| # | Part | Transcription has | Drawing shows | Kind | Confidence |
|---|------|-------------------|---------------|------|------------|
| 1 | Volume wiper / TO PHONES load | `vca.rs:52` `Vphones_port signal_output output 0`; `voice.rs` never calls `phones::circuit`; `voice.cir:677` leaves `signal_output` attached only to that 0 V source, so the volume wiper (`output`) carries no phones load in the whole voice. The isolated bench (`vca.rs:63-66`) does add the phones inputs. `archive-transcription.md` ("Whole-voice phones loading/volume is implemented"; "Current code retains the pot and both phones input loads") says the opposite. | The unlabeled VOL pot's wiper drives both J35 SIGNAL OUT and an arrow to TO PHONES (crop 560x420+4280+2120); block diagram p.12 shows VOL feeding SIG OUT and PHONES. The phones amplifier inputs themselves are on KLM-128 (not my section), but the connection is drawn here. | missing connection (whole voice) / notes contradict netlist | high (netlist fact) |
| 2 | C43 (EG2 trigger pulse capacitor, .022) | `envelopes.rs:165` `n.c("45", ...)`, `voice.cir:347` `C45 eg2_trigger_collector eg2_trigger_ac 22n`; the notes also call it C45. | Printed "C43 .022" between Q22 collector line and the R191/D28 node, in both scans: crop 330x230+680+2900 (and 1000x560+200+2700); alt-003 native 480x300+80+1240. No C43 element exists elsewhere in `voice.cir`. Value, nodes and orientation are correct. | wrong designator | high |
| 3 | J22 INITIAL GAIN normal | `panel.rs:67` gives J22 a normal to ground; `voice.cir:738` `RJ22_normal 0 initial 1m`; notes: "unpatched J22 normal is ground". | J22 is drawn with tip contact and grounded sleeve only; no switched normal contact (crop 170x200+4200+2470; 520x330+4040+2330; alt-003 150x110+1960+1170). Compare J13, drawn with an explicit normal arrow to ground (crop 200x200+3580+1300). Unpatched, the D22 anode floats on the drawing. Electrical effect is negligible because D22 is reverse-biased by the R125/R122 divider either way, but the normal is not on the drawing and is not disclosed as an assumption. | invented normal (switch wiring) | medium-high |
| 4 | Filter clipping diodes D9, D10 (HP) and D20, D21 (LP) | `filters.rs:98` names them `Dlimit1`/`Dlimit2` in both filters (`voice.cir:589-590, 630-631`). | Antiparallel diodes D10/D9 across R99 (crop 500x400+3950+760) and D20/D21 across R117 (crop 450x380+3740+2130). Topology and orientation (one each way) are correct. | traceability (missing designator) | high |
| 5 | FC ADJ trimmers VR7 (HP) and VR8 (LP) | `filters.rs:140` `net.pot("fctrim", ...)` for both (`voice.cir:606-607, 647-648`). | VR7 100KB FC ADJ between + and -, wiper via R76 1M (crop 1000x800+3550+1100); VR8 100KB via R128 1M (crop 600x500+3780+2780). Wiring and values are correct. | traceability | high |
| 6 | Op-amp halves in the filters | `filters.rs:96, 124` `Xgain`, `Xcontrol` in both filters. | HP buffer is IC8 pins 5/6/7, LP buffer IC11 pins 3/2/1, HP control IC12 pins 3/2/1, LP control IC12 pins 5/6/7 (crops 330x260+3880+1060 and 450x420+3620+2420). Inputs and outputs are wired correctly; only the IC identity and half are not recorded in the element names. | traceability | high |
| 7 | LED1 (MG) and unlabeled volume pot | `modulation.rs:55` `Dled`; `vca.rs:51` pot `volume`. | LED1 GD4-203RD, anode via R152 4.7K, cathode to -15 V (crop 500x260+2950+1860). The volume pot carries no designator or value on the drawing (crop 560x420+4280+2120); the panel calls it POWER/VOLUME (owner's manual p.3) and spec p.2 lists "P. Switch and volume". | traceability; value inferred (disclosed in `vca.rs:49-50`) | high |
| 8 | Numerical helpers not on the drawing | `devices.rs:28` / `voice.cir:22` `Ranchor unused_emitter 0 1e15` (Q1 emitter is open on Mori's drawing); `filters.rs:79` / `voice.cir:578` `Rp3_ground` 1 mOhm (HP pin 3 is a direct ground); `filters.rs:84` / `voice.cir:621` `Rp3_signal` 1 mOhm (LP pin 3 is a direct wire); 1 mOhm pot end stops (`net.rs:140-163`); `.ic v(triangle_drive)=.001` (`modulation.rs:60`, `voice.cir:286`). | None of these are on the drawing. | extra part (helper) | high |
|   | Disclosure | Ranchor and the MG `.ic` are disclosed only in `archive-transcription.md`, not in the builder comments; Rp3_ground/Rp3_signal are not disclosed anywhere (harmless wires); the pot end stops are disclosed in `net.rs`. | | | |

Minor naming hazard (no finding): each filter subcircuit uses a local node called `raw` for the
op-amp output while the top level has a global supply node `raw` (`Vraw raw 0 18`, `voice.cir:139`).
In ngspice, subcircuit-internal names are local, so they are not joined; worth renaming to avoid a
future mistake.

## 2. Per block: parts counted and verdict

Counts are of electrical parts (resistors, capacitors, diodes, transistors, op-amp halves or
chips, pots and rheostats). Jacks are counted separately because the transcription models their
normals in `panel.rs`.

| Block | Drawing | Netlist (`voice.cir`) | Differences explained | Verdict |
|-------|---------|-----------------------|-----------------------|---------|
| Shared rail and HP-to-LP | R110 470, C25 220u/16V (+ to ground), R108 2.2K, R109 47 (crops 700x330+3550+560, 500x400+3950+760, 700x1100+4260+880) | 4 (lines 142-143, 657-658) | none. The rail feeds R105, IC9 pin 6, R115 and IC10 pin 6 only. HP out (C14 right) -> R108 -> node with R109 -> IC10 pin 3 traced end to end. | correct |
| HPF (IC9, IC8b, IC12a) | 16 R (R76, R78, R79, R91, R92, R93, R96, R98, R99, R100, R101, R103, R104, R105, R106, R107), 5 C (C14 33u, C15 .001, C16 10u, C26 .0033, C27 .001), 2 D, 5 pots (VR7 100KB, VR17 100KA, VR18 100KA, VR19 10KB, VR20 100KB), 3 ICs; J14 | 16 R + Rp3_ground, 5 C, 2 D, 5 pots, 3 subckts (lines 574-615) | Rp3_ground helper only | correct |
| LPF (IC10, IC11a, IC12b) | 14 R (R94, R95, R97, R111, R112, R113, R115, R116, R117, R127, R128, R129, R130, R131), 5 C (C28 .001, C29 .0033, C30 .001, C31 10u, C32 33u), 2 D, 5 pots (VR8, VR21 100KB, VR22 10KB, VR23 100KA, VR24 100KA), 3 ICs; J21 | 14 R + Rp3_signal, 5 C, 2 D, 5 pots, 3 subckts (lines 617-656) | Rp3_signal helper only | correct |
| Main VCA and SIGNAL OUT | 9 R printed (R118 180K, R119 1K, R120 100K, R121 220, R122 1M, R123 6.2K, R124 1M / R126 680K rank alternatives, R125 100K), 3 C (C33 1u/50V, C34 100p, C35 10u), D22, Q19 (C945 selected), IC11b, VOL pot; J22, J35, TO PHONES | 8 R (one rank resistor), 3 C, D22, Q19, X11b, volume pot, Vphones_port (lines 660-678) | rank table (crop 480x320+2960+2740): Orange/Yellow fit only R126, Green/Blue only R124, as coded. Phones load absent (finding 1). J22 normal added (finding 3). | correct inside the block; voice-level omission |
| EG1 | 13 R (R155 2.2K, R156 33K, R157 100K, R158 220K, R159 1K, R160 2K, R162 15K, R163 20K, R164 2.7K, R165 2.7K, R166 10M, R167 1M, R194 3.3K), 2 C (C38 3.3u, C39 Ta 6.8u), 3 D, Q20, IC19 (6 MOS), IC18a/b, 3 rheostats (VR27/28/29 2MA); J20, J11 | 13 R, 2 C, 3 D, Q20, X19, X18a/b, 3 rheostats (lines 288-314); J20 normal line 740 | none | correct |
| EG2 | 28 R (R161, R168-R193, R200), 4 C (C40 Ta 6.8u, C41 .0033, C42 10u, C43 .022), 6 D (D26-D31), Q21, Q22, IC20a/b, IC21, IC22 (6 MOS), IC23 (6 inverters), 5 pots/rheostats (VR31 10KB sustain, VR31 1MA release, VR32 1MA, VR33 2MA, VR34 2MA); J27, J23 | 28 R, 4 C, 6 D, Q21, Q22, X20a/b, X21, X22, X23a-f, 5 pots/rheostats (lines 325-382); J27 normal line 739 | C43 named C45 (finding 2). The drawing itself duplicates VR31 (sustain and release); the code's `sustain` alias is a fair resolution and is disclosed. | correct except designator |
| MG | 11 R (R144 1K, R145 4.3K, R146 2.7K, R147 2.2K, R148 48, R149 20K, R150 100K, R151 10M, R152 4.7K, R153 10M, R154 8.2K), C22 .1, D14, LED1, Q17, Q18 (N-JFET), IC14, IC15a/b, VR25 10KB, VR26 1MB; J3, J7 | 11 R, C22, D14, Dled, J17, J18, X14, X15a/b, 2 pots (lines 261-285) + `.ic` | `.ic` helper only | correct |
| Korg35 (Mori) | R1 47k, R2 680, R3 470k, R4 10k, R5 820, R6 10k, Q1-Q3 2SC1623, Q4 2SK94, Q5 2SA812 | 11 + Ranchor (lines 17-30) | Ranchor helper only | correct |

### Checks behind the verdicts

Korg35 (KORG35.pdf p.3, crop 6000x9000+2700+7500 rotated 90 degrees; Q5 and Q1 detail from the
same frame): pin 1 -> R1 -> node b1; pin 2 -> R2 -> b1; b1 = Q1 collector; Q1 base on the bias
node with R3 from pin 8 and the Q2/Q3 bases; Q1 emitter (arrow) is open; Q2 C/B/E = pin 3 /
bias / pin 4; Q3 = pin 4 / bias / pin 5; pin 5 also drives the N-JFET Q4 gate; Q4 upper channel
end -> R4 to pin 8 and Q5 base; lower end -> R6 to pin 6 and R5 to pin 7; Q5 is PNP with the
emitter (arrow) on pin 8 and collector on pin 7. The netlist subckt matches pin for pin. On the
main drawing pin 8 = +15 V, pin 6 = filtered negative rail, pin 7 -> buffer + input, pin 1 <-
control amp, pin 2 <- 15K/220 divider, which agrees with Mori's numbering.

HPF and LPF: pin 3 grounded (HP) / input (LP); input via R100 20K -> R104 47 -> C15 .001 ->
pin 5 (HP) / C28 .001 pin 5 to ground (LP); C26/C29 .0033 pin 4 -> feedback node with
R107/R111 220 to ground and R106/R113 5.6K parallel C27/C30 .001 to the peak wiper; buffer
+ input <- pin 7, - input with C16/C31 10u -> R101/R116 4.7K to ground, R99/R117 270K and two
antiparallel diodes to the output; C14/C32 33u to the out node; R92/R127 2.2K out -> wiper,
VR19/VR22 10KB out-wiper-ground. Control amps non-inverting: R93/R94 100K output -> -,
R98/R97 4.7K - -> ground, R96/R95 10K + -> ground, summing bus on +. Junction checks: the C15
wire crosses the C26 lead without a dot (crop 300x380+3900+700); the R100 lead crosses the
rail jog without a dot (crop 500x400+3680+880); R98 and R97 cross the + wire without dots.
J14 and J21 tips feed VR17/VR24 tops with normals from "FROM EG-2"/"FROM EG2" (crop
400x300+4130+1080), i.e. EG2 TO VCF, as coded.

VCA: Q19 NPN, collector = R123 6.2K / R121 220 node, emitter (arrow) = C35 / R120, base lead
down to R124 and R126, both drawn between base and the control node (crop 200x130+4060+2240,
520x330+4040+2330). R125 100K from FROM EG2 (EG2 TO VCA, IC21 output), R122 1M to ground,
D22 anode on J22 tip, cathode on control. IC11b + grounded, R118 180K and C34 100p feedback,
C33 1u -> R119 1K -> VOL top (check point 19), VOL bottom ground, wiper -> J35 and TO PHONES.

EG1 (crops 1000x700+1300+2440, 450x420+1880+2560, 420x380+1620+2700): J20 tip -> D24 cathode;
J20 normal from the J27 tip line (traced along y about 3110 from x about 440 to 1500); R158
220K pull-up; D23 -> R157 100K -> Q20 base, R156 33K; collector R155 2.2K, VR27 to the delay
terminal, D25 anode on the terminal; R194 3.3K -> C39 Ta 6.8u; R167 1M -> IC19 pin 6; R166 10M
pin 6 -> pins 1/5/10; pins 3/8/13 joined; pin 11 via VR29 from the R159 1K / R160 2K divider;
pin 9 via VR28 to ground; pin 12 = C38 3.3u and IC18 pin 3; IC18b inverts via R163 20K / R162
15K; R164/R165 2.7K divider to J11. MOS symbols: P-channel on pin 11, N-channel on pin 9, as
in the subckt mapping.

EG2 (crops 1000x800+300+1980, 420x380+400+2060, 450x400+380+2380, 360x330+640+2330,
560x330+820+2200, 1000x560+200+2700, 1000x800+800+2200, 520x700+760+2450, 520x420+220+2740):
R169 43K from +15 V to the top of the 10KB sustain pot, R168 2.7K across the whole pot, wiper
(check point 39) -> VR32 bottom and R171; IC22 pins 1/2/13 to +15 V; pin 4 -> R178 1K -> VR32;
pins 5 and 9 joined; pin 3 = IC23 pin 8 = C41 lower / D26 cathode; pin 6 = IC23 pin 6 (R188
right end); pin 8 -> release VR31 -> pin 12; pin 10 = IC23 pin 10 = R182 right end; pin 11 via
VR33 from R180 470 / R179 680. IC21 follower -> TO VCA, R177 and R181 43K. Q21 base: R181,
R176 150K to -15 V, R182 100K; collector R184 100K, R200 47K -> C41/D26/R183 -> IC23 pin 11.
IC20a: - via R177, feedback R173, + from wiper via R171 with R172 to ground; output -> R170 1K
-> J23 and -> R174 10K into IC20b (R175 feedback) -> R161 1K -> TO VCF. Trigger: J27 tip ->
D31 cathode; J27 normal from R80 100K (crop 1000x500+300+1640); R193 220K, D27 -> R187 100K ->
Q22, R186 33K, R185 10K; Q22 collector -> IC23 pin 1 and C43; pin 2 -> VR34 -> C42 10u (D30
anode on C42); R190 1M -> inverter -> R189 100K -> inverter (out pin 6) -> inverter (out pin
8); R188 10M from the R190 node to pin 6; C43 -> R191 1M / D28 -> R192 1M / pin 13; pin 12 ->
D29 cathode, anode on the pin 5 input. The J27 tip line crosses the sleeve-ground wire without
a dot (crop 200x230+330+2820).

MG (crops 1000x620+2420+1960, 330x290+2440+1960, 400x330+2840+2140): Q17 and Q18 are N-JFETs
(gate arrows pointing in); channels from the common rate-feed node to the VR26 1MB ends; VR26
wiper -> IC14 pin 2; C22 .1 pin 2 -> pin 6; Q17 gate <- R151 10M <- IC15b pin 7; Q18 gate <-
R153 10M <- IC15a pin 1; R149 20K, R150 100K Schmitt; R147 2.2K -> VR25 10KB -> R148 48 ->
ground, wiper -> R154 8.2K -> rate feed; D14 anode on IC15a output, cathode -> R145 4.3K -> J7,
R146 2.7K; R144 1K -> J3 and TO TOTAL MODULATION; R152 4.7K -> LED1 -> -15 V. The triangle wire
crosses the square-wave lead without a dot.

Parts list (p.11) cross-checks that are consistent with the transcription: tantalum 3.3u x1
(C38) and 6.8u x2 (C39, C40); electrolytic 33u x2 (C14, C32), 220u x1 (C25); 2SC945 special
selected x1 (Q19); 2SC1685S x13 (includes Q20-Q22); MC14007 x2 (IC19, IC22); TL082 x1 (IC18);
KORG35 x2; 10M solid x7 (four of them R151, R153, R166, R188); rotary 2MA x6 (VR27, VR28, VR29,
VR33, VR34 plus portamento), 1MA x2 (VR32, release VR31), 10KB x4 (VR19, VR22, VR25, sustain
VR31); semi-fixed 100kB includes VR7, VR8.

## 3. Unclear readings I could not settle

- R127 value: the rotated label reads "2.2" with the K hidden under the C32 symbol (crop
  110x150+3990+2160; alt-003 40x70+1855+1035). 2.2K, as coded and matching R92, is the most
  likely reading.
- R148 is printed "48 ohm" in both scans (crop 200x150+2830+2420; alt-003 120x90+1240+1180), not
  an E-series value. The code follows the print.
- R169 is printed "43K" without a decimal point in both scans (crop 160x120+390+2540; alt-003
  110x90+180+1170). The code default is 43K as the project lead set. Spec p.2 says "Sustain
  level (0~5V)", which 43K cannot reach (about 0.7 V); the drawing alone cannot settle it.
- IC23 hold chain: the inverter whose output is labelled 4 has its input labelled "9" in both
  scans (crop 520x230+880+2730), where pin 3 is expected (the later inverter is 9 -> 8). Probably
  a misprint or a 3 that looks like a 9. No effect on the netlist, which uses one subckt per gate.
- Parts list p.11 lists "100KA x 8" and "100KA x 4" (crop 600x700+1680+470); the second is
  probably 100KB (the drawing marks VR20/VR21 cutoff as 100KB). The drawing wins; the code uses
  linear pots everywhere, so taper is not modelled anyway.
- Volume pot value and taper: not printed on KLM-127. The 10kA value comes from "Printed 10KA x1"
  in the parts list, and it is not shown that this item is the POWER/VOLUME pot.
- MG Q17/Q18 type and rank are not printed at the parts; the parts list has 2SK30(O) x4 and
  2SK30(GR) x4. The O-rank assignment is an inference (disclosed).
- J22: a switched normal may exist physically, but none is drawn (finding 3).

## 4. What I did not read or check

- KLM-128 and KLM-129: the phones amplifier, the EG1 distribution resistors R1, R2, R18-R21
  (`aux_vca.rs:eg1_distribution`) and the J15 normal; the IC6 total-modulation buffer that
  supplies `to_vcf` (I checked only that "FROM T.EXT" is that buffer's output); the mixer and
  keyboard beyond tracing R80 to the J27 normal.
- Device model parameters, op-amp and CMOS macro behaviour, and power pins of the dual op-amps
  and the 4069 (not drawn); I did not run any simulation.
- The alternative scan was used only for spot checks (R127, R169, C43, J22, the LPF area).
- Earlier review files, including the `r1` directory in the scratchpad, were not read.
