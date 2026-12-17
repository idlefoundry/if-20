# VCO1 converter, ramp, reset and shapers

The source is service PDF page 4, KLM-127 OLD PRODUCTION, rendered at 300 dpi.
Coordinates below give width x height +x +y on the primary scan. The independent
review is `review/transcription-r1-pitch.md`; the builders it checked are at
`2c66ae6`. Device cards are the typed D15 models, with their limits in
`components.md`. Positions are electrical fractions under A5; defaults are
uncalibrated. Open output jacks add no element; their tip and sleeve nodes are
identified below. The generated table lists the electrically used terminals.

The eight selected 100k resistors R25, R27, R26, R24, R23, R22, R21 and R20
remain physically connected. Contacts after one, two and four sections give
4', 8' and 16'. At 32' the contact is open and all eight sections lead to the
summing node; T12 removes the old sum-to-sum resistor. IC3 drives Q6's common
emitter through R28. Its left half senses the ladder current; its right half,
with the common exponential bus and VR1's individual pitch adjustment,
provides the ramp's sink current. Q6's package pins are collector/base/emitter
4/5/3 for the left half and 2/1/3 for the right half. Both D15 cards are
identical, with the matching and low-current limits stated in `components.md`.
VR2 is the 10KB null track between IC3's pins 1 and 5; its wiper goes through
R29 to -15 V. R203/R201/R202 retain the small reference current.

C2 discharges through R15 and the grounded-gate Q5 cascode. Q1 buffers the
ramp from the ideal +18 V node. The R17/R16 divider sets Q2's threshold;
Q3, Q4 and D4 provide the regenerative reset. C3 and C4 decouple +15 V.
C1 AC-couples the buffer to the saw node and R13 returns that node to ground.
IC2.a compares the saw against VR9's width reference; R2/R1 attenuate its
pulse. The comparator output `pulse_drive` also feeds the ring modulator's
D1, despite the drawing calling the arrow RING and its receiving box VCO-1
(review U4). D2/D3 and IC2.b fold the saw into the triangle branch. R4's saw
branch, the attenuated pulse and the triangle feed SW-1 in `mixer.md`.

T1 puts Q5's gate on ground. Crop 700 x 600 +2560 +480 shows the gate crossing
the pair collector without a junction dot, then reaching the ground symbol;
alternative crop 900 x 700 +4900 +1500 agrees. Crop
1000 x 700 +1880 +820 gives the converter and VR1; crop
640 x 760 +2780 +560 gives the shapers. The range ladder's input end is in
560 x 330 +1730 +820. VR2's two ends are not both continuous in either scan:
primary 260 x 230 +2180 +1000 and alternative 330 x 330 +4270 +2000 jointly
support pins 1/5, review U1. This is retained as an open reading. `pullup_base`
is the legacy node name for Q4's collector; the table explicitly preserves
collector/base/emitter terminal order.

`TIMING_ESR_ASSUMED` is the archive's added 10 ohm series loss, absent from
the drawing. It remains named, rather than presented as a printed resistor.
The timing capacitor's source terminal therefore ends at `timing_terminal`
before that resistor. This assumption needs qualification against a real
unit's reset waveform. The bench uses a 1 uA current kick after 1 ms of
settling, with 10 us edges; it imposes no capacitor `.ic` and constrains no
op-amp output. The kick is a short-bench condition, not a calibrated note.

The table has 55 parts. It counts Q6.a/b as two electrical halves of one
physical 2SC1583 G package, and IC2.a/b as two halves of one uPC4558 package.
There are 31 printed fixed resistors, one declared timing resistor, five
capacitors, three variable tracks, two JFETs, three other BJTs, four diodes,
three amplifier instances and the closed SW-2 contact at default 8'. At 32'
there is one fewer element. Page 11's aggregate list supplies one 6200 pF
polystyrene capacitor (C2), two 427 ohm metal-film parts here (R16/R17), one
2SC1583 G pair here, one O and one GR JFET here, two 2SC1685 S and one
2SA564 S here. C1/C4 use two of twelve 10 uF electrolytics. VR1 and VR2 use
one 100KB and one 10KB semi-fixed track; VR9 is the one printed 1MB control.
There is no inventory entry for the added timing resistor. Carbon resistors
and Mylar capacitors cannot receive a full per-designator inventory check
(D12). Inventory crop coordinates are recorded in `keyboard.md`.

`pitch_tables_match_code_and_netlist_part_for_part` checks this exact table
against the typed parts and emitted elements. The independent literal mapping
in `reviewed_pitch_elements_and_typed_parts_are_bijective_with_named_fixes`
checks the reviewed netlist's values and nodes. `pitch_inventory_classes_and_package_pins_match_sources`
checks the named inventory classes and package pins. The range and selector
positions are enforced by `range_and_waveform_contacts_follow_the_drawing`.
`each_pitch_section_and_all_six_together_converge_for_five_ms` checks each
section and all six joined, on the Linux workstation with ngspice 47, at default tolerances
and Gear order 2. That 5 ms test establishes convergence and complete finite
input, not factory calibration or a rendered reference note.

<!-- generated vco1 parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R25 | 100 kohm | vco1_cv, vco1_ladder1 |  |  |
| R27 | 100 kohm | vco1_ladder1, vco1_ladder2 |  |  |
| R26 | 100 kohm | vco1_ladder2, vco1_ladder3 |  |  |
| R24 | 100 kohm | vco1_ladder3, vco1_ladder4 |  |  |
| R23 | 100 kohm | vco1_ladder4, vco1_ladder5 |  |  |
| R22 | 100 kohm | vco1_ladder5, vco1_ladder6 |  |  |
| R21 | 100 kohm | vco1_ladder6, vco1_ladder7 |  |  |
| R20 | 100 kohm | vco1_ladder7, vco1_sum |  |  |
| VR2 | 1e4 ohm; fraction 0.5 | vco1_null1, vco1_null_wiper, vco1_null5 |  | 10KB; null pins 1/5 combined from both scans for VCO1, review U1; provisional D15 null law. |
| R29 | 2.2 kohm | vco1_null_wiper, vn |  |  |
| R203 | 220 kohm | vp, vco1_small_reference |  |  |
| R201 | 1 kohm | vco1_small_reference, 0 |  |  |
| R202 | 10 Mohm | vco1_small_reference, vco1_sum |  |  |
| IC3 | TL081_NULL | 0, vco1_sum, vco1_log_output, vp, vn, vco1_null1, vco1_null5 | 3,2,6,7,4,1,5 |  |
| Q6.a | Q2SC1583 | vco1_sum, exp_control, vco1_common | 4,5,3 | 2SC1583 G matched package half; identical D15 cards, common emitter pin 3. |
| Q6.b | Q2SC1583 | vco1_sink_source, vco1_pitch_control, vco1_common | 2,1,3 | 2SC1583 G matched package half; identical D15 cards, common emitter pin 3. |
| D5 | D1S1555 | vco1_common, 0 |  |  |
| R28 | 10 kohm | vco1_log_output, vco1_common |  |  |
| C5 | 100 pF | vco1_sum, vco1_log_output |  |  |
| VR1 | 1e5 ohm; fraction 0.5 | vp, vco1_pitch_trim_wiper, vn |  | 100KB semi-fixed high-pitch adjustment; electrical fraction, uncalibrated by default. |
| R19 | 470 kohm | vco1_pitch_trim_wiper, vco1_pitch_control |  |  |
| R18 | 100 ohm | vco1_pitch_control, 0 |  |  |
| Q5 | J2SK30AO | vco1_sink_drain, 0, vco1_sink_source | 3,2,1 | 2SK30A O; gate crosses pair collector without a dot and goes to ground, T1. |
| Q1 | J2SK30AGR | raw, vco1_ramp, vco1_buffer | 3,2,1 |  |
| Q2 | Q2SC1685S | vco1_reset_drive, vco1_reset_drive, vco1_divider | 2,3,1 |  |
| Q3 | Q2SC1685S | vco1_reset_collector, vco1_reset_drive, vco1_ramp | 2,3,1 |  |
| Q4 | Q2SA564S | vco1_pullup_base, vco1_reset_collector, vp | 2,3,1 | 2SA564 S; collector is pullup_base (legacy node name), emitter on +15 V. |
| D4 | D1S1555 | vco1_pullup_base, vco1_reset_drive |  |  |
| R15 | 10 kohm | vco1_ramp, vco1_sink_drain |  |  |
| R14 | 10 kohm | vco1_buffer, 0 |  |  |
| R17 | 427 ohm | vp, vco1_divider |  |  |
| R16 | 427 ohm | vco1_divider, 0 |  |  |
| C2 | 6.2 nF | vp, vco1_timing_terminal |  | 50 V polystyrene; drawing connects +15 V to ramp directly, separated here by the declared series loss. |
| TIMING_ESR_ASSUMED | 10 ohm | vco1_timing_terminal, vco1_ramp |  | 10 ohm added series loss, absent from the drawing; retained assumption, never a printed resistor. |
| C3 | 100 nF | vp, 0 |  |  |
| C4 | 10 uF | vp, 0 |  | 10 uF, 16 V; positive terminal first, as drawn. |
| C1 | 10 uF | vco1_buffer, vco1_saw |  | 10 uF, 16 V; positive terminal first, as drawn. |
| R13 | 10 kohm | vco1_saw, 0 |  |  |
| R10 | 300 kohm | vp, vco1_pw_reference |  |  |
| R11 | 100 kohm | vco1_pw_reference, 0 |  |  |
| VR9 | 1e6 ohm B; fraction 0 | vco1_pw_reference, vco1_pw_wiper, vco1_pw_low |  |  |
| R12 | 1 kohm | vco1_pw_low, 0 |  |  |
| IC2.a | OA4558 | vco1_pw_wiper, vco1_saw, pulse_drive, vp, vn | 3,2,1,8,4 |  |
| R2 | 100 kohm | pulse_drive, vco1_pulse |  |  |
| R1 | 6.8 kohm | vco1_pulse, 0 |  |  |
| R4 | 100 kohm | vco1_saw, vco1_saw_wave |  |  |
| D2 | D1S1555 | vco1_saw, vco1_positive_rectifier |  |  |
| D3 | D1S1555 | vco1_negative_rectifier, vco1_saw |  |  |
| IC2.b | OA4558 | vco1_negative_rectifier, vco1_triangle_sum, vco1_triangle_drive, vp, vn | 5,6,7,8,4 |  |
| R8 | 100 kohm | vco1_positive_rectifier, vco1_triangle_sum |  |  |
| R9 | 100 kohm | vco1_triangle_drive, vco1_triangle_sum |  |  |
| R5 | 100 kohm | vco1_negative_rectifier, 0 |  |  |
| R6 | 10 kohm | vco1_triangle_drive, vco1_triangle |  |  |
| R7 | 100 kohm | vco1_triangle, vp |  |  |
| SW-2.contact | 0.1 ohm | vco1_ladder2, vco1_sum |  | Selected range tap; 0.1 ohm under D16/T12. Highest range contact is open. |
<!-- end generated vco1 parts -->
