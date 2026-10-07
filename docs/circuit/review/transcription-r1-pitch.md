# Review r1: pitch side of KLM-127 OLD PRODUCTION

Reviewer: independent, fresh context. Scope: keyboard pitch voltage, trigger and portamento; VCO1 and VCO2 (converter, pairs, ramp, reset, shapers, scale switching, pulse width); waveform selectors SW-1 and SW-4; ring modulator; mixer; common pitch modulation (master tune, MG and EG1 frequency modulation, wheel, total-modulation amplifier and its normals).

Sources used: primary scan `Korg_MS-20_Service_Manual.pdf` page 4 rendered at 300 dpi (4961 x 3509 px, file `r1/p4-04.png`); alternative scan `Korg_MS-20_Service_Manual-alt.pdf` page 4 at 300 dpi (9238 x 6742 px, `r1/alt4-04.png`); parts list page 11; block diagram page 12; specifications pages 2 and 3; adjustment pages 13 and 14; owner's manual page 9 for panel names. Crop coordinates below are `WxH+X+Y` on the primary 300 dpi page unless marked "alt". Every crop I cite is saved in `scratchpad/review/r1/`.

Transcription under review: builders in `packet/crates/ms20-lab/src/blocks/` (keyboard.rs, vco.rs, waveforms.rs, ring.rs, panel.rs, voice.rs, aux_vca.rs, devices.rs, logic.rs), `packet/voice.cir`, `packet/archive-transcription.md`.

## 1. Findings, most serious first

### F1. Cascode JFET gates Q5 (VCO1) and Q8 (VCO2) are on the summing node; the drawing grounds them

- Kind: wrong node. Confidence: high (both scans, both oscillators).
- Transcription: `vco.rs` lines 145-149, `Jcascode sink_drain sum sink_source MS_JO_ASSUMED`, with the comment "gate is the virtually grounded range/sum node". `voice.cir` line 458 (VCO1) and line 524 (VCO2): `Jcascode sink_drain sum sink_source`. The notes say the same at line 111: "Q5/Q8=2SK30A(O) cascode D/G/S=sink drain/sum/right-pair collector".
- Drawing, VCO1: crop `480x260+2450+760` (also `700x500+2560+480`). The Q5 gate arrow is fed from a lead that runs left and then straight down to a ground symbol at about (2774, 937). On its way down it crosses the Q6 pin 2 to Q5 source line at y ≈ 882, and there is no dot at that crossing. The IC3 summing node (top line from SW-2 through C5 to Q6 pin 4) ends at Q6 pin 4. Between Q6 pins 4 and 2 there is a visible gap, so the summing node never reaches Q5. The alternative scan, crop alt `900x700+4900+1500`, shows the same: gate lead, then a crossing without a dot, then ground.
- Drawing, VCO2: crop `300x220+2740+1610` (also `760x560+2560+1320`). The Q8 gate is wired the same way: down to ground, crossing the Q7 pin 2 to Q8 source line with no dot. The Q7 collector lines are separate; see crop `200x90+2420+1670`.
- Correction: tie the gate of each cascode JFET to node `0`. Source = right-pair collector and drain to R15/R59 = ramp side are correct as transcribed.
- Why it matters for the connection: the summing node is only a virtual ground. With the gate on it, the JFET's gate capacitance (5.6 pF and 2.6 pF in the card) and its leakage sit on the IC3/IC7 summing node. The drain-gate capacitance also couples the ramp side (R15/R59) into that node at every reset. None of this is on the drawing.

### F2. The mixer resistor for VCO2 is printed R77, not R72

- Kind: wrong designator. The value (100 k) and the nodes are correct. Confidence: high (both scans).
- Transcription: `waveforms.rs` lines 56-58, `n.r("72_mixer", "mix2", "mix_sum", 100_000.0)` with the comment "Native primary crop supports R 72 ... The drawing duplicates J 4 R 72". `voice.cir` line 567: `R72_mixer mix2 mix_sum 1e5`. Notes lines 148-150 say the same.
- Drawing: crop `300x200+3530+1720` reads "R77" followed by IC8's pin label "2", then "100K". The alternative scan, crop alt `900x700+6600+3200`, reads the same "R77 2 / 100K". R77 is not used anywhere else in the transcription; the HPF control block has R76, R78 and R79 but no R77. So the drawing does not duplicate R72. R72 is only the 100 k from J4's tip to ground (crop `300x260+1560+700`), which is transcribed correctly.
- Correction: rename to R77 and drop the claim that the drawing duplicates R72.

### F3. The VCO2 PITCH pot is printed "VR2 100KB", not VR12; the transcription uses VR12 without saying so

- Kind: designator, unclear on the drawing. The value (100 kB) and the nodes are correct. Confidence: medium.
- Transcription: `vco.rs` line 142, `n.pot("12", "vp", "interval_wiper", "vn", ...)`; `voice.cir` lines 521-522, `R12_hi` and `R12_lo`. Notes line 101: "VCO2 interval VR12 100kB".
- Drawing: crop `330x170+2130+1400` prints "VR2 100KB" twice beside the PITCH pot. The alternative scan, crop alt `1000x800+3700+2550`, also prints "VR2" twice. That repeats the designator of the VCO1 offset trimmer "VR2 10KB" (crop `260x230+2180+1000`). VR12 appears nowhere in the parts of the page I read.
- The drawing itself is inconsistent, but VR12 is the transcriber's own choice. It should be recorded as an assumption, with the printed "VR2" quoted.

### F4. A self-loop resistor stands in for the open top contact of each scale switch

- Kind: extra part not on the drawing (numerical artefact). Confidence: high. Severity: low.
- Transcription: `vco.rs` lines 63-74. For `range_sections == 8` the loop reaches `i == 7`, where `node == "sum"`, so it emits `Rrange_contact sum sum 0.001`, a resistor with both ends on one node. This happens for VCO1 at 32' and VCO2 at 16'. The default `voice.cir` uses 8' on both oscillators, so this line is not in the packet's netlist.
- Drawing: crop `560x330+1730+820` (VCO1) shows the 32' contact as an isolated terminal with no connection. Crop `1000x700+1700+1500` shows the same for VCO2's 16' contact. With the switch there, the full eight-resistor ladder simply ends at the summing node. Nothing should be emitted.

### F5. Element names do not carry the drawing designators for most active parts, and pot halves look like fixed-resistor designators

- Kind: traceability and naming. Connectivity is not affected. Severity: low.
- Both VCO blocks name their active devices by function instead of designator: `Xlog` (IC3/IC7), `Qlog` and `Qexponential` (Q6/Q7 halves), `Dlog` (D5/D6), `Jcascode` (Q5/Q8), `Jbuffer` (Q1/Q12), `Qthreshold` (Q2/Q11), `Qreset` (Q3/Q10), `Qpullup` (Q4/Q9), `Dreset` (D4/D7). The null trimmer is `Rnull_factory_*` (VR2/VR5) and the scale switch is `Rrange_contact` (SW-2 and the VCO2 SCALE switch).
- Pots are written as `R<n>_hi` and `R<n>_lo`. Some of these share a subcircuit with a fixed resistor of the same number:
  - block one: `R1_hi` (VR1) with `R1` (6.8 k), and `R9_hi` (VR9) with `R9` (100 k);
  - keyboard: `RVR4` and `RVR10` use a different convention again.
- Elsewhere, `R11_hi`/`R15_hi`/`R16_hi` (VR11/VR15/VR16), `R6_hi` (VR6) and `R13_hi`/`R14_hi` (VR13/VR14) collide with R11, R15, R16, R6, R13 and R14 of the VCO1 block when the whole netlist is read.
- The node name `pullup_base` is Q4/Q9's collector, not a base. The topology is right; only the name misleads.

### F6. A mixer crossing without a junction dot is treated as a junction, and the notes do not say so

- Kind: documentation of an unclear reading. Confidence that the transcription's electrical choice is right: high.
- Drawing: crop `240x160+3540+1680` and alt `330x250+6900+3400`. The wire from R75 runs to R73's left end, and the wire from R90 runs down to IC8 pin 2. In both scans these two wires cross with no dot.
- Taken literally, R75 and R73 would sit in series from the VCO1 level wiper to IC8's output, leaving IC8 with no negative feedback. That is not a workable mixer, so the crossing must be a junction.
- `waveforms.rs` lines 53-61 join all four (R75, R77, R90, R73) at `mix_sum`, which is right. Notes lines 145-160 do not record the missing dot.

No other value, node, pinout, polarity or switch-wiring discrepancy was found in my section.

## 2. Per block: parts on the drawing vs the netlist

| Block | Drawing (parts) | Netlist (elements) | Differences, explained | Verdict |
|---|---|---|---|---|
| Keyboard ladder (crop `520x260+400+1000`) | 4 of 37 contacts drawn, compressed middle. Visible: 6.8K, 403 (oval), 403 terminal (bare zigzag), 427 x2 labelled plus 1 unlabelled oval, 61.9K x2 | 1 closed key contact (stimulus), 6.8k, 18 x 403 + 403 terminal, 18 x 427, 18 x 61.9k | Interior expanded as a regular pattern; disclosed (`keyboard.rs` 5-15, notes lines 400-414). Parts list p11 gives MF 403 x18, MF 427 x22 (18 + R16/R17/R57/R58) and MF 61.9k x17, which is one fewer than the 18 in the netlist; disclosed, and an alternative builder is offered | Visible parts match; interior unverifiable |
| Keyboard CV, portamento, CV out (crops `1000x700+330+940`, `560x560+1020+940`, `560x620+1460+900`, `250x200+1560+990`) | R34, R35, VR4, R33, IC4a (pins 2/3), R30, VR10, R31, C7, Q23 K30A(GR), C6 .22, IC5 3140 (3/2/6, null 1/5), VR3, R32, R46, J26, J33, R207 = 18 | All 18, with J26 as `RJ26_normal`, J33 as the `keyboard_cv` node and R207 in panel.rs | Q23 drain/source orientation is a disclosed choice (symmetric JFET) | Match |
| Trigger and hold (crops `1000x720+300+1300`, `420x380+620+1330`) | R141, R88, R87, IC13a (1/2/3), R85, C17, R84, R83, IC13b (5/6/7), D11, R82, R81, J32, R80, R89, LED2, C21, R142, Q16, R140, R143, C20, C19, R139, R137, R135, C18, Q15, Q14, R138, R136, D13, D12, Q13, R86, unlabelled diode, R133, R134, R132 = 39 | 38 elements plus the J32 node | LED2 is `Dkey_led`; the unlabelled diode is `Dkey_detect` (disclosed). Diode polarities, Q13/Q16 NPN and Q14/Q15 PNP pinouts, and the Q14 base to ground all check | Match |
| Common pitch modulation (crops `700x500+1430+520`, `760x420+1960+500`, `300x230+1960+540`, `300x260+1560+700`) | J4, R71 10K, R72 100K, IC6b (5/6/7), VR15 100KA, R43, J6, VR16 100KA, R44, VR11 100KB, R36 10M, IC4b (5/6/7), R39 110K, R37 33K, R40, R38 100Ω = 16 | 14 in `MS_BLOCK_pitch` + `RJ4_normal` + `RJ6_normal` | R40 printed "511K"; taken as 5.11k from the parts list (disclosed; see U2). J4 normal = MG triangle via R144/J3 "TO TOTAL MODULATION" (crop `760x460+2560+2060`) | Match |
| VCO1 core (crops `1000x700+1880+820`, `260x200+2340+860`, `400x330+2600+520`, `480x260+2450+760`, `640x380+1900+1140`) | SW-2, R25 R27 R26 R24 R23 R22 R21 R20, R203, R201, R202, IC3, VR2, R29, C5, R28, Q6 C1583, D5, VR1, R19, R18, Q5, R15, C2 6200P, Q1, R14, Q2, Q3, Q4, D4, R17, R16, C3, C4, C1, R13 = 37 | 37 + `Rtiming_esr_assumed` + `.ic ramp=14` | ESR and initial condition are disclosed (`vco.rs` 170, 181). Q6 pins 4/5/2/1/3 and the Q2-Q4/D4 pinouts check. **Q5 gate is wrong (F1)** | One wrong node |
| VCO1 shapers and PW (crops `640x560+2780+560`, `420x330+2990+960`, `200x200+3000+700`) | R10 300K, R11 100K, VR9 1MB, R12 1K, IC2a (2/3/1), R2, R1 6.8K, R4, D2, D3, IC2b (6/5/7), R8, R9, R5, R6 10K, R7 to +15, SW-1 = 17 | 17 | No dot at the VR9-feed/saw crossing; correctly not joined | Match |
| VCO2 core (crops `1000x700+1700+1500`, `420x400+2240+1540`, `260x220+2230+1820`, `400x330+2570+1340`, `300x220+2740+1610`, `520x360+2200+1380`) | VCO-2 SCALE switch, J24, R41 R54 R52 R53 R48 R49 R50 R51, R205, R204, R206, IC7 (2/3/6, null 1/5), VR5, R42, C8, R45, Q7, D6, VR6, R56, R47, PITCH "VR2", R55 75K, Q8, R59, C11 3000P, Q12, R60, C12, R61, Q9, Q10, Q11, D7, R57, R58, C10, C9 = 40 | 40 + `Rtiming_esr_assumed` + `Vsaw2_port` (0 V wire, disclosed in voice.rs 328) + `.ic` | **Q8 gate is wrong (F1)**. PITCH designator differs (F3) | One wrong node |
| VCO2 comparator and SW-4 (crops `700x650+3060+1380`, `380x330+3250+1460`, alt `900x700+5900+2800`) | R70 100K, R69 22K, IC6a (2/3/1), R63 100K, R64 6.8K, SW-4 two ganged poles = 6 | 7 (`RSW4signal`, `SW4reference`) | Left pole top to bottom: ring, pulse, pulse, saw; common to VR14. Right pole common to ground; contacts 1 and 3 to IC6 pin 3. Matches `waveforms.rs` 21-38 | Match |
| Ring modulator (crop `440x300+3130+1740`, `420x220+2880+1780`) | D1, D8, R3, R68, IC1 4011 (gates 9/8→10, 13/12→11, 2/1→3, 6/5→4), R65 47K, R66 100K to −15, R67 4.7K = 8 parts (11 counting gates) | 11 | 4011 supply pins are not drawn; +15/ground is assumed and disclosed (notes lines 489-490) | Match |
| Mixer (crops `560x760+3450+1060`, `300x200+3530+1720`) | VR13 100KA, VR14 100KB, R75, R77, R90, J13, R73, R74 33K, IC8a (2/3/1) = 9 | 8 + `RJ13_normal` | R77 named R72_mixer (F2); crossing without a dot (F6) | Match except the designator |

## 3. Unclear readings

U1. VCO1 null trimmer VR2 (crop `260x230+2180+1000`; alt `330x330+4270+2000`; compare VR5 at `260x220+2230+1820`). Each scan shows only one end of VR2 joined to IC3:
- In the primary scan, the left end goes to the lower-left corner of the IC3 body (the pin 5 position) and the right end is a dead stub.
- In the alternative scan, the right end goes up to the lower-right corner (the pin 1 position), the left end is a dead stub, and the pin 5 stub is broken.

Together the two scans support both ends being connected, as on VR5 and VR3. The transcription's pins 1/5 connection is accepted, but it rests on combining the two scans. Not settled from either scan alone.

U2. R40 is printed "511K" in the primary scan (crop `160x100+2300+600`). The alternative scan (alt `1000x700+4100+1100`) shows "5.11K" with a faint dot. The parts list (p11, metal film) has "1/4W 1% 5.11kΩ x 1" and no 511k. The specification's ±100 cent master tune is also far closer to 5.11k than to 511k. 5.11k is accepted; this is disclosed in the notes (line 104).

U3. The J6 normal source is printed "FG-1" in both scans (crop `300x230+1960+540`; alt `900x600+3300+1100`). The block diagram on p12 shows the J6 EG1/EXT attenuator normalled from EG1, and spec p2 gives "EG 1 envelope signal normal output (−5V ~ 0V)". Reading it as EG-1 is accepted. The `eg1_vco` divider (KLM-128 R1/R2) is on another drawing and was not checked.

U4. Off-sheet labels (crops `640x560+2780+560` and `420x220+2880+1780`). IC2 pin 1 goes to an arrow labelled "RING", while D1's anode is fed from a box labelled "VCO-1". The names differ but this is the only consistent pairing, so the transcription's `pulse_drive` to D1 link is accepted.

U5. SW-4 right pole (crop `380x330+3250+1460`; alt `900x700+5900+2800`). The drawn wiper arrow at position 2 ends on, or just beside, the wire that joins contacts 1 and 3. Read literally in the alternative scan, the wiper would ground the reference at position 2 as well. Only the transcription's reading (contact 2 open) gives distinct pulse and square positions, and it matches the spec's VCO2 waveform list (saw, square, pulse, ring). Accepted.

U6. Keyboard ladder interior (crop `520x260+400+1000`). The middle 33 contacts are not drawn, and the parts list counts 17 metal-film 61.9k against the transcription's 18. The writer discloses this and offers a 17-shunt alternative. It cannot be settled from these sources.

U7. Q23 drain and source are not lettered (crop `560x560+1020+940`). The writer's assignment is disclosed as a choice.

U8. Mixer crossing without a dot (F6). Electrically it must be a junction.

## 4. What I did not read or check

- Other drawings: the KLM-128 and other pages are outside this drawing. That covers the EG1 three-way distribution (R1/R2 to `eg1_vco`), the control wheel and J28, the noise source feeding SW-1's white-noise contact, and the photocoupler. No wheel-to-pitch path exists on KLM-127 page 4 or on the block diagram; the spec (p3) lists the wheel only as a patch output, and the transcription has no hardwired wheel pitch input. That is consistent, but the wheel network in `panel.rs` was not checked against its drawing.
- Neighbouring blocks: MG internals, EG1/EG2, filters, VCA and power supply, except where they meet my nets (the J3 "TO TOTAL MODULATION" source and the TO VCF destination).
- Device models, op-amp, null-port and CMOS macro internals, and the numerical options were not judged; they are declared assumptions.
- Packet files not in my input list: `archive-esp.md`, `archive-esp.rs`, `power.rs`, `power-parts.md`. I did not read them.
- No simulations were run.
- Not every value on page 11 was reconciled against every carbon or Mylar part; the list omits those classes. I checked 2.94k, 4.27k, 5.11k, 110k, 403/427/61.9k, the polystyrene 3000p/6200p, polypropylene 0.22µ, the transistor and FET ranks, and the semiconductor counts.
- Adjustment pages 13-14 and owner's manual p9 were used only for panel names and the trimmer roles (high = VR1/VR6, low = VR2/VR5). Adjustment page 14 covers the VCF and is not relevant.
