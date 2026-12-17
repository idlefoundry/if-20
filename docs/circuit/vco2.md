# VCO2 converter, ramp, reset and comparator

The source is service PDF page 4, KLM-127 OLD PRODUCTION, rendered at 300 dpi.
Coordinates below give width x height +x +y on the primary scan. The independent
review is `review/transcription-r1-pitch.md`; the builders it checked are at
`2c66ae6`. Device cards are the typed D15 models, with their limits in
`components.md`. Positions are electrical fractions under A5; defaults are
uncalibrated. Open output jacks add no element; their tip and sleeve nodes are
identified below. The generated table lists the electrically used terminals.

R41, R54, R52, R53, R48, R49, R50 and R51 form the eight-section 100k ladder.
The one-, two- and four-section contacts give 2', 4' and 8'; at 16' the contact
is open. T12 removes the highest-range self-loop. The drawing gives this
SCALE switch no legible SW designator; `SCALE2.contact` is an explicit alias.
J24's normal joins `vco1_cv` to `vco2_cv`, with its sleeve at ground.

IC7, Q7 and the reference R205/R204/R206 repeat VCO1's logarithmic converter.
The common exponential bus is produced once, by IC4.b in `total.md`.
VR6 sets VCO2's high-pitch adjustment and VR5 its null; both default to an
uncalibrated midpoint. The PITCH track across the rails additionally drives
the right-hand base through R55 75k. Its printed label is VR2 100KB, twice,
which conflicts with VCO1's 10KB null VR2. T9 retains that reading as
`VR2.PITCH`; the archive's unexplained VR12 name is withdrawn. The drawings
identify a part by its section and stated alias, not by a silently invented
number.

Q8's gate is grounded under T1. Its sink current discharges C11 through R59;
Q12 buffers the ramp from +18 V. Q11 senses R57/R58's half-rail reference;
Q10, Q9 and D7 reset the ramp. C10/C9 decouple +15 V. C12 AC-couples the
buffer to `vco2_saw`; R61 returns that node to ground. This is also IC6.a's
negative input and SW-4's saw contact. T12 removes `Vsaw2_port`, a zero-volt
helper that merely split this one drawn wire into saw and saw2 aliases.
R70/R69 bias IC6.a's positive input, unless SW-4's right pole grounds it.
The diode-fed ring input uses the comparator's full output; R63/R64 attenuate
the waveform-selector branch. SW-4's two poles belong to `mixer.md`.

Primary crops are 1000 x 700 +1700 +1500 (ladder and converter),
760 x 560 +2560 +1320 (ramp, Q8 and comparator), and
700 x 650 +3060 +1380 (comparator, switch and mixer). Alternative crops
700 x 600 +5100 +3000 and 1000 x 800 +3700 +2550 confirm the grounded Q8
gate and VR2 PITCH label. The primary PITCH label is also in
330 x 170 +2130 +1400. No new value disagrees with the reviewer.

The archive's added 10 ohm `TIMING_ESR_ASSUMED` remains a visible assumption
in series with C11, absent from the drawing. It must be revisited with real
reset waveforms. A 1 uA bench current kick after 1 ms replaces the archive's
imposed ramp history; there is no `.ic` or UIC. Package pin conventions and
the Q7 matched-pair limits are the same as VCO1's.

The table has 47 parts: 25 printed fixed resistors, one assumed timing
resistor, five capacitors, three variable tracks, seven transistor instances
(including Q7's two halves and the two JFETs), two diodes, two amplifiers,
a range contact at 8' and J24's normal. The highest range removes one
contact. Page 11 lists one 3000 pF polystyrene capacitor (C11). R57/R58
complete the four 427 ohm VCO resistors which, with eighteen keyboard
intertaps, account for its twenty-two 427 ohm parts. This section uses the
other listed 2SC1583 G pair, another O and GR JFET, two 2SC1685 S and one
2SA564 S. C9/C12 use two 10 uF electrolytics. VR5/VR6 contribute one
10KB and one 100KB semi-fixed track; the 100KB PITCH part matches the
single printed 100KB rotary entry despite the duplicated designator.
Carbon and Mylar classes are omitted under D12. Inventory crops are in
`keyboard.md`.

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

<!-- generated vco2 parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R41 | 100 kohm | vco2_cv, vco2_ladder1 |  |  |
| R54 | 100 kohm | vco2_ladder1, vco2_ladder2 |  |  |
| R52 | 100 kohm | vco2_ladder2, vco2_ladder3 |  |  |
| R53 | 100 kohm | vco2_ladder3, vco2_ladder4 |  |  |
| R48 | 100 kohm | vco2_ladder4, vco2_ladder5 |  |  |
| R49 | 100 kohm | vco2_ladder5, vco2_ladder6 |  |  |
| R50 | 100 kohm | vco2_ladder6, vco2_ladder7 |  |  |
| R51 | 100 kohm | vco2_ladder7, vco2_sum |  |  |
| VR5 | 1e4 ohm; fraction 0.5 | vco2_null1, vco2_null_wiper, vco2_null5 |  | 10KB between the drawn IC7 pins 1/5; provisional D15 null law. |
| R42 | 2.2 kohm | vco2_null_wiper, vn |  |  |
| R205 | 220 kohm | vp, vco2_small_reference |  |  |
| R204 | 1 kohm | vco2_small_reference, 0 |  |  |
| R206 | 10 Mohm | vco2_small_reference, vco2_sum |  |  |
| IC7 | TL081_NULL | 0, vco2_sum, vco2_log_output, vp, vn, vco2_null1, vco2_null5 | 3,2,6,7,4,1,5 |  |
| Q7.a | Q2SC1583 | vco2_sum, exp_control, vco2_common | 4,5,3 | 2SC1583 G matched package half; identical D15 cards, common emitter pin 3. |
| Q7.b | Q2SC1583 | vco2_sink_source, vco2_pitch_control, vco2_common | 2,1,3 | 2SC1583 G matched package half; identical D15 cards, common emitter pin 3. |
| D6 | D1S1555 | vco2_common, 0 |  |  |
| R45 | 10 kohm | vco2_log_output, vco2_common |  |  |
| C8 | 100 pF | vco2_sum, vco2_log_output |  |  |
| VR6 | 1e5 ohm; fraction 0.5 | vp, vco2_pitch_trim_wiper, vn |  | 100KB semi-fixed high-pitch adjustment; electrical fraction, uncalibrated by default. |
| R56 | 470 kohm | vco2_pitch_trim_wiper, vco2_pitch_control |  |  |
| R47 | 100 ohm | vco2_pitch_control, 0 |  |  |
| VR2.PITCH | 1e5 ohm B; fraction 0.5 | vp, vco2_interval_wiper, vn |  | Printed VR2 100KB twice; alias VR2.PITCH distinguishes VCO1 null VR2, replacing undocumented VR12 (T9). |
| R55 | 75 kohm | vco2_interval_wiper, vco2_pitch_control |  |  |
| Q8 | J2SK30AO | vco2_sink_drain, 0, vco2_sink_source | 3,2,1 | 2SK30A O; gate crosses pair collector without a dot and goes to ground, T1. |
| Q12 | J2SK30AGR | raw, vco2_ramp, vco2_buffer | 3,2,1 |  |
| Q11 | Q2SC1685S | vco2_reset_drive, vco2_reset_drive, vco2_divider | 2,3,1 |  |
| Q10 | Q2SC1685S | vco2_reset_collector, vco2_reset_drive, vco2_ramp | 2,3,1 |  |
| Q9 | Q2SA564S | vco2_pullup_base, vco2_reset_collector, vp | 2,3,1 | 2SA564 S; collector is pullup_base (legacy node name), emitter on +15 V. |
| D7 | D1S1555 | vco2_pullup_base, vco2_reset_drive |  |  |
| R59 | 10 kohm | vco2_ramp, vco2_sink_drain |  |  |
| R60 | 10 kohm | vco2_buffer, 0 |  |  |
| R57 | 427 ohm | vp, vco2_divider |  |  |
| R58 | 427 ohm | vco2_divider, 0 |  |  |
| C11 | 3 nF | vp, vco2_timing_terminal |  | 50 V polystyrene; drawing connects +15 V to ramp directly, separated here by the declared series loss. |
| TIMING_ESR_ASSUMED | 10 ohm | vco2_timing_terminal, vco2_ramp |  | 10 ohm added series loss, absent from the drawing; retained assumption, never a printed resistor. |
| C10 | 100 nF | vp, 0 |  |  |
| C9 | 10 uF | vp, 0 |  | 10 uF, 16 V; positive terminal first, as drawn. |
| C12 | 10 uF | vco2_buffer, vco2_saw |  | 10 uF, 16 V; positive terminal first, as drawn. |
| R61 | 10 kohm | vco2_saw, 0 |  |  |
| R70 | 100 kohm | vp, vco2_vco2_reference |  |  |
| R69 | 22 kohm | vco2_vco2_reference, 0 |  |  |
| IC6.a | OA4558 | vco2_vco2_reference, vco2_saw, vco2_comparator, vp, vn | 3,2,1,8,4 |  |
| R63 | 100 kohm | vco2_comparator, vco2_vco2_pulse |  |  |
| R64 | 6.8 kohm | vco2_vco2_pulse, 0 |  |  |
| SCALE2.contact | 0.1 ohm | vco2_ladder4, vco2_sum |  | Selected range tap; 0.1 ohm under D16/T12. Highest range contact is open. |
| J24.normal | 0.1 ohm | vco1_cv, vco2_cv |  | Drawn VCO2 CV switched normal, unpatched; 0.1 ohm under D16/T12. |
<!-- end generated vco2 parts -->
