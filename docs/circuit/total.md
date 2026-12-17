# Master tune and total pitch modulation

The source is service PDF page 4, KLM-127 OLD PRODUCTION, rendered at 300 dpi.
Coordinates below give width x height +x +y on the primary scan. The independent
review is `review/transcription-r1-pitch.md`; the builders it checked are at
`2c66ae6`. Device cards are the typed D15 models, with their limits in
`components.md`. Positions are electrical fractions under A5; defaults are
uncalibrated. Open output jacks add no element; their tip and sleeve nodes are
identified below. The generated table lists the electrically used terminals.

J4's switched normal receives the modulation generator's triangle output.
Its tip `total_modulation` has R72 100k to ground, and R71 10k to IC6.b's
positive input. The follower sends `to_vcf` to the filters and VR15's top.
VR15's wiper enters IC4.b's sum through R43. J6's normal receives the
EG1 distribution's VCO branch on KLM-128; its tip `external_pitch` goes
to VR16's top, and the wiper enters through R44. Both sleeves and both
attenuator bottoms are ground. The drawing's FG-1 normal label is read
as EG1 from the block diagram, review U3.

VR11 spans the +15 V and -15 V rails. Its master-tune wiper enters
through R36 10M. IC4.b sums all three sources with R39 110k feedback
and R37 33k at its positive input. R40 5.11k and R38 100 ohm attenuate
the output to the shared `exp_control` bus. That one bus reaches the
left bases of both Q6 and Q7, with no duplicated common amplifier.
The wheel is a patch output on KLM-128; no wheel-to-pitch normal is
invented in this section.

Primary crop 1000 x 500 +1430 +480 shows the buffer and sum, with
760 x 420 +1960 +500 covering the master and output divider.
R40 appears as 511K in primary 160 x 100 +2300 +600, but alternative
1000 x 700 +4100 +1100 shows the faint decimal in 5.11K. Page 11 gives
one 5.11k metal-film resistor and no 511k entry. Review U2's accepted
5.11k reading is retained. J4's normal is the MG triangle through R144,
not a direct forced LFO at the attenuator. The short standalone bench
substitutes ideal sources only at the absent MG and EG1 boundaries.

The table has sixteen parts: nine fixed resistors, three tracks, two
amplifier halves and two switched normals. R39 110k and R40 5.11k
account for the single listed metal-film part in each class; R38
accounts for one of two listed 100 ohm metal-film parts (VCO2 R47
is the other). VCO1 R18 is also 100 ohm, with a bare zigzag rather than
the oval, so three total resistors are not an inventory contradiction.
VR11's B label and VR15/VR16's A labels come from the drawing. The
list's duplicated 100KA rows cannot supply a separate ordinary B
count. IC4.b and IC6.b complete the packages whose other halves are
in the keyboard and VCO2. Carbon parts are not listed under D12.
Inventory crop coordinates are in `keyboard.md`.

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

<!-- generated total parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R71 | 10 kohm | total_modulation, total_mod_plus |  |  |
| R72 | 100 kohm | total_modulation, 0 |  |  |
| IC6.b | OA4558 | total_mod_plus, to_vcf, to_vcf, vp, vn | 5,6,7,8,4 |  |
| IC4.b | OA4558 | total_exp_plus, total_exp_sum, total_exp_output, vp, vn | 5,6,7,8,4 |  |
| VR15 | 1e5 ohm A; fraction 0 | to_vcf, total_mg_wiper, 0 |  |  |
| R43 | 100 kohm | total_mg_wiper, total_exp_sum |  |  |
| VR16 | 1e5 ohm A; fraction 0 | external_pitch, total_eg_wiper, 0 |  |  |
| R44 | 100 kohm | total_eg_wiper, total_exp_sum |  |  |
| VR11 | 1e5 ohm B; fraction 0.5 | vp, total_master_wiper, vn |  |  |
| R36 | 10 Mohm | total_master_wiper, total_exp_sum |  |  |
| R37 | 33 kohm | total_exp_plus, 0 |  |  |
| R39 | 110 kohm | total_exp_output, total_exp_sum |  |  |
| R40 | 5.11 kohm | total_exp_output, exp_control |  | Primary 511K glyph resolved to 5.11k by alternate scan and the single 5.11k metal-film inventory entry, review U2. |
| R38 | 100 ohm | exp_control, 0 |  |  |
| J4.normal | 0.1 ohm | mg_triangle, total_modulation |  | Drawn MG triangle normal through its source's R144; 0.1 ohm under D16/T12. |
| J6.normal | 0.1 ohm | eg1_vco, external_pitch |  | Printed FG-1 read as EG1 from block diagram; distribution is on KLM-128, review U3. |
<!-- end generated total parts -->
