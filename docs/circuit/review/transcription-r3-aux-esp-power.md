# Review r3: KLM-128 auxiliary board, KLM-129 ESP, KLM-127 OLD supply

Reviewer: independent, fresh context. Date 2026-10-07. No simulations were run.

Crop coordinates are in 300 dpi renders. "pri6" is `Korg_MS-20_Service_Manual.pdf` PDF page 6 (printed page 5) rendered at 4961x3509. "pri4" is the same file's PDF page 4 (printed page 3, KLM-127 OLD PRODUCTION). The alternative scan uses different page numbers. Its PDF page 5 ("Circuit diagram (2)", 8742x5921 at 300 dpi) is the KLM-128/129 drawing and is called "alt5". Its PDF page 4 ("Circuit diagram (1)", 9238x6742) is called "alt4". Crops are given as WxH+X+Y.

The legend on the block diagram (PDF page 12) settles what the circled numbers mean. They are check points ("CHECK POINT ○ KLM127, ◯ KLM128, □ KLM129"), not connectors, and their diagonal leader lines are callouts, not wires. Several readings below depend on this.

## 1. Findings, most serious first

| # | Part | Transcription | Drawing | Kind | Confidence |
|---|---|---|---|---|---|
| 1 | KLM-128 MVCA R14 2.2k and the R12/VR2 feedback | `aux_vca.rs` l.13-20: `R14 mvca_light_output -> mvca_second_sum`, R12 and VR2 both directly `mvca_drive -> mvca_second_sum`. `voice.cir` l.708-710 is the same. The note in `archive-transcription.md` l.299-301 says "photoresistor ... to R14 2.2k -> IC3b negative input". | The photoresistor lands directly on the IC3 pin 6 node (junction dot). R14 runs from the pin 6 node up to a junction. From that junction, VR2 22KB and R12 10K are in parallel to output pin 7. So the feedback is R14 + (R12 ‖ VR2), and the photocell is the only input element. pri6 1000x800+3600+480; zoom 400x250+3950+560. Confirmed on alt5 1900x1500+6800+1200. | wrong node | high |
| 2 | KLM-128 S&H R4 | `sample_hold.rs` l.9: `R4 sh_buffer sh_source 4700`; `voice.cir` l.684 `4.7e3`. The note at l.265 says "R4 4.7k". | Printed "R4 470Ω" in both scans. This makes the acquisition time constant into C1 0.1 µF ten times shorter. pri6 1000x700+1580+500; zoom 400x300+2030+680; alt5 2000x1300+2800+1100. | wrong value | high |
| 3 | KLM-129 VR7 (SIG LEVEL 1MB) upper end | `archive-esp.rs` l.33-41: pot upper = `esp_first` (IC7a output, pin 1). `archive-esp.md` l.6: "upper=IC7a output1". | The upper end runs by a separate wire to the junction between C16 and C15, the midpoint of the back-to-back capacitors, not to pin 1. R53/C17 alone return to pin 1. pri6 450x300+400+1900 (also 1000x600+200+1850); alt5 1500x900+300+3600. As a result the 1e15 Ω `coupling_anchor` (l.50-52), which is justified as a "floating DC midpoint", is not needed: that midpoint has a DC path through VR7. | wrong node | high |
| 4 | KLM-129 C5 (high-cut section 2, midpoint to IC5 output) | `archive-esp.rs` l.91 and l.114: 15 nF. `archive-esp.md` l.19: "C5/C7=15nF". No conflict is disclosed. | Printed "C5 0.15" in both scans, while C7, C8 and C9 are printed ".015". The value is probably 0.15 µF (10x). Mylar caps are not in the parts list, so the list cannot settle it. pri6 300x200+1800+1990; alt5 1600x800+2400+3700. | wrong value (undisclosed source conflict; may be a print error) | high on the reading, low on which value was installed |
| 5 | Phones input network in the whole voice | `phones.rs` builds R42/R47 4.7k into two virtual grounds, but `voice.cir` has no phones block. `signal_output` appears only in `Vphones_port signal_output output 0` (l.677), and no R41-R47 or IC5 lines exist for it. The notes claim the opposite: `archive-transcription.md` l.240, 245-246 ("retains the pot and both phones input loads") and l.511. | The volume wiper feeds both J35 and "TO PHONES" (pri4 1000x700+3900+2050). TO PHONES reaches KLM-128 point (7), which feeds R42 4.7K and R47 4.7K, each to a virtual ground (2.35 kΩ total) (pri6 1000x560+1430+1180). The voice netlist leaves the wiper unloaded. | missing parts (in netlist) | high (netlist content); `voice.rs` was not read |
| 6 | KLM-128 J15 MVCA CONTROL normal | `panel.rs` l.71: switched normal `eg1_mvca -> mvca_control`, removed when a cable is inserted (l.159-173); `voice.cir` l.741 `RJ15_normal`. | No switch contact is drawn. The FROM EG-1 line ends in a junction dot on the J15 tip/R22 node, so the EG1 MVCA branch (R20 10K/R21 20K, about 6.7 kΩ Thevenin) stays permanently connected and a patched source drives against it. The diagonal from (6) is a check-point callout. KLM-127 switched jacks (J4, J6, J26) instead show an arrow-headed normal contact touching the tip (pri4 300x250+1950+560). pri6 300x260+3650+1050; alt5 1900x1500+6800+1200. The block diagram (PDF p.12) only shows EG1 entering the CONTROL INPUT jack, which does not decide the question. | switch wiring | medium |
| 7 | KLM-129 J9 AMP OUT "grounding normal" | `archive-esp.rs` l.57-59: `J9normal esp_amplifier_out 0 0.001` when unpatched. `archive-esp.md` l.10; `panel.rs` l.133-134. | J9 is a plain tip/sleeve jack. Its tip joins the R47/R46 node, and the diagonal from check point (2) is a callout crossing the sleeve leg without a dot. J5, J29, J30 and J17 are drawn in the same pattern, and the writer models those without a normal. pri6 300x300+1050+2300; alt5 800x600+2100+4600. Electrically small (R46 is shorted when unpatched), but the part is not on the drawing. | extra part / switch wiring | medium-high |
| 8 | KLM-128 noise IC4 halves | `noise.rs` l.41-44: `X4a` = white stage, `X4b` = pink stage. The note at l.367 says "IC4a 4558 minus". | The white stage uses pins 6(−)/5(+)/7, so it is IC4b. The pink stage uses pins 2/3/1, so it is IC4a. pri6 400x300+960+650. No electrical effect with separate macros. | pinout (half labelling) | high |
| 9 | KLM-129 C15/C16 designators | `archive-esp.rs` l.48-49: C15 output to midpoint, C16 midpoint to R50. | C16 sits next to the IC7a output and C15 next to R50. Both are 1 µ/50 V with "+" at the midpoint. pri6 450x300+400+1900. | designator swap (no value effect) | high |
| 10 | KLM-129 IC4 (CD4069) third inverter output label | `archive-esp.md` l.47 lists "5->6" with no remark. | The drawing prints the output of the 5-input inverter as "3". This is a pin-label erratum like the disclosed 339 "3"; pin 6 is right per the CD4069 pinout. pri6 450x150+2350+2470. | unclear reading (undisclosed erratum, no effect) | high |

Everything else in my section matched the drawing part by part and terminal by terminal:

- Values and nodes in the noise generator, sample-and-hold (apart from R4), EG1 distribution, MVCA (apart from R14/R12/VR2), wheel, button and phones. The phones block matched `phones.rs`.
- The ESP preamp (apart from VR7), both filters (apart from C5), envelope follower, threshold/S-trigger, both LEDs, the F/V converter and CV output.
- Diode, LED and electrolytic polarities: TR3 base grounded; emitter (arrow lead) on R32/C6; collector open. D1 anode on the gate. D2 anode on ground. D4/D1/D2/D3 on KLM-129. D15/D18 anodes on raw negative; D16/D19 cathodes on +raw. D40 and D41.
- Pin numbers for the 4558, 339 (4/5→2, 6/7→1, 8/9→14, 10/11→"3" i.e. 13), TL081 and CA3140 nulls, 7815 (1 in, 2 gnd, 3 out) and 7915 (2 in, 1 gnd, 3 out), checked against the data sheets.
- The supply: transformer centre tap to ground, top end to D16 and D15, bottom end to D19 and D18. C23 +raw, C24 + to ground. The +18 V raw feeds IC16 pin 1 and the VCO1/VCO2 buffer JFET drains Q1/Q12 (pri4 800x500+2550+450 and 600x300+2650+1350). `voice.cir` raw is an ideal 18 V source feeding exactly those two drains (disclosed "ideal rails").

## 2. Per-block parts counts

| Block | Drawing | Transcription | Difference explained | Verdict |
|---|---|---|---|---|
| KLM-128 noise | 9 R (R28, R30-R37), 5 C (C2, C5-C8), VR3, TR2, TR3, IC4 (2 halves); J19, J25 | 9 R, 5 C, VR3, QTR2, QTR3, X4a/X4b | Extra, all disclosed: `Rnoise_anchor` 1e15, `DTR3av` assumed breakdown junction, `Vnoise_random` + `Bav_noise` seeded current | matches; half labels swapped (#8) |
| KLM-128 S&H | 11 R (R3-R11, R13, R38), C1, VR1, F1, D1, IC1, IC2 (2 halves); J2, J5, J8 | same 11 R, C1, VR1 (two halves), JF1, D1, X1, X2a/X2b | none | R4 value wrong (#2) |
| KLM-128 EG1 distribution | 6 R (R1, R2, R18-R21); J12 | 6 R | none | matches (values agree with the metal-film list: 1k×3, 2k×3, 10k×1, 20k×2 overall) |
| KLM-128 MVCA | 11 R (R12, R14-R17, R22-R27), VR2, photocoupler (LED+LDR), TR1, D2, IC3 (2 halves); J10, J15, J16 | 11 R, VR2, Q1, D2, X3a/X3b, Dphotoled, Bphoto | Extra, disclosed assumptions: `Vsense`, `Bphotocharge`, `Rphotomemory`, `Cphotomemory` | R14 topology wrong (#1); J15 normal (#6) |
| KLM-128 wheel / button | 10KB centre-tapped pot; push switch MS-102; J28, J31 | two 5k halves (disclosed inference), button 1 mΩ / 1e15 anchor (disclosed) | none | matches drawing (the ±5 V spec conflict is disclosed) |
| KLM-128 phones | 6 R (R41-R43, R45-R47), IC5 (2 halves); J34 | `phones.rs`: 6 R, X5a/X5b. `voice.cir`: 0 | whole block absent from the voice | builder OK; voice omits loads (#5) |
| KLM-128 decoupling | C3, C4 100 µ/16 V | `C128_C3`, `C128_C4` in `voice.cir` | none | matches |
| KLM-129 preamp + amp out | R46, R47, R49, R50, R51, R53, C15, C16, C17, VR7, IC7 (2 halves); J1, J9 | same, plus `coupling_anchor` (disclosed, but its justification fails) and `J9normal` (not on drawing) | see #3, #7, #9 | VR7 node wrong |
| KLM-129 low cut | R52, R45, R55, R56, C10, C12, VR6 (2 gangs), IC6a | same | none | matches (R52/R45 crossing without a dot confirmed) |
| KLM-129 high cut + filter out | R39-R44, C5, C7, C8, C9, VR5 (4 gangs), IC6b, IC5a (IC5b "NC"); J17 | same | none | C5 value (#4) |
| KLM-129 envelope / trigger / LEDs | R1-R9, R11, R19-R21, R34, R35, R48 (16 R), C1, D1, D4, 2 LEDs, TR5, VR3, IC1 (2 halves); J29, J30 | same 16 R, C1, D1, D4, 2 LEDs, QTR5, VR3, X1a/X1b | none | matches |
| KLM-129 F/V + CV out | R10, R12-R17, R22-R33, R36-R38, R54 (23 R), C2, C3, C4, C6, C11, D2, D3, TR2, IC2 (4 quarters), IC4 (6 inverters), IC3, VR1, VR2, VR4, VR6 (2 gangs); J18 | same 23 R, 5 C, 2 D, QTR2, X2a-d, X4_0-5, X3, VR1, VR2, VR4, VR6 ×2 | IC2/IC4 package supplies are a disclosed inference | matches |
| KLM-129 decoupling | C13, C14 100 µ/16 V | `board_decoupling` | none | matches |
| KLM-129 totals | R1-R17, R19-R56 = 55 R (no R18 found on the drawing); C1-C17 = 17 C | 55 R, 17 C | none | — |
| KLM-127 OLD supply | fuse, switch, transformer, D15, D16, D18, D19, C23, C24, IC16, IC17, C37, C36, D40, D41 (15) | same 15 in `power.rs` | the transformer, fuse and switch are boundary parts, disclosed | matches; C23 1000 µ (drawing, both scans) vs 10000 µ (list) is disclosed |

Parts-list cross-checks that agree:

- C7 47 pF is the single 50 V-47 pF ceramic. C3/C4 on KLM-129 are the 220 pF ×2. C2 12000 pF is the single styrol part.
- 16 V-100 µF ×4 are KLM-128 C3/C4 and KLM-129 C13/C14. 16 V-10 µF ×12 includes C36, C37 and KLM-128 C5 and C8. 25 V-470 µF ×1 is C24.
- 2SC-644R ×1 is TR3. µPC339C ×1. MC-14069B ×2. The photocoupler is HTV-P873-G35-201B.
- 7815/7915 on the drawing correspond to µPC14315 and µA79M15 in the list (disclosed).

## 3. Unclear readings I could not settle

- **C5 on KLM-129.** It is printed 0.15 in both scans, but 0.015 elsewhere would give equal-capacitor sections. The drawing value has 10:1 capacitors and Q ≈ 1.6. The original part cannot be settled from these sources (finding #4).
- **J15.** The drawing shows the EG1 MVCA branch hard-wired, with no contact drawn. It could be a drafting simplification of a switched jack, and the PCB view (alt PDF p.7, KLM-128C, a later revision) cannot show the contacts (finding #6).
- **TR3 lead identity.** The arrow on the upper lead, the one tied to R32/C6, is only a thickened blob at the native 200 dpi scan (pri6 120x140+570+880, magnified 6x). I accept emitter = upper lead, moderate confidence.
- **"1S-1885×6 (SM-1-02)".** The annotation gives a quantity of six while only four rectifiers are drawn, so D40/D41 may be 1S-1885 rather than the 1S-1555 that `power.rs` l.83-86 calls the "default drawing diode type". I found no default-type note on PDF page 4. The list shows only 1S-1555 ×33, so the rectifiers are unlisted (pri4 450x170+640+490).
- **KLM-128 VR2 "22KB" semi-fixed.** The parts list has no 22 k semi-fixed resistor; it lists only SR19R 10kB ×6 and 100kB ×7. I count only five 10 kB trimmers elsewhere in the drawings, so the list may imply 10 k here. The transcription follows the drawing.
- **Two 4-gang 100 kC pots.** VR5 and VR6 are each marked "100KC×4", but the list has "Printed 4-ganged 100KC ×1". This is not a transcription error.
- **Disclosed errata that I confirm as printed.** CA3140 output labelled "1" (should be 6); 339 last output labelled "3" (should be 13); the wheel's ±5 V specification against ±15 V rail ends; VR3 (KLM-129) printed "10K" with no taper.

## 4. What I did not read or check

- I did not read `voice.rs` or any other packet file outside the brief's list. The phones finding (#5) therefore rests on `voice.cir` and the notes only.
- Not read: `components.md`, `esp.md`, `manifest.md`, or anything in `~/Code/ms20-circuit` / `ms20-reference` beyond the packet.
- Not checked: device and macro parameters (MS4558, MS339, MSCA3140NULL, MS4069, photocell law, avalanche current law), pot tapers and the `cut_r` mapping, numerical trims, or any simulation behaviour.
- KLM-127 internals beyond the interfaces in my section were not checked: the volume pot and TO PHONES, J6's EG1 normal, and the VCO +18 V drains.
- The KLM-128C PCB view (alt PDF p.7) was only glanced at, as a later revision.
- I did not check whether KLM-129 belongs in `voice.cir`. Noted only: `voice.cir` contains no ESP nodes, even though `panel.rs` defines ESP ports `esp_*`. KLM-129 C13/C14 are therefore also absent from the voice.
- The adjustment pages beyond printed page 12 (the power ripple check, 2 mVp-p) were not compared with any measurement.
