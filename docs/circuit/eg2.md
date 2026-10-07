# EG2 hold, attack, decay, sustain and release

The source is `Korg_MS-20_Service_Manual.pdf` page 4, KLM-127 OLD
PRODUCTION, rendered at 300 dpi. Crop coordinates below are width x height
+x +y on that render, unless another source or rotation is stated. The reviewed
builders are at `2c66ae6`; findings are in
`review/transcription-r2-filters-vca-eg.md`. Device cards are D15's typed
models, with their confidence limits in `components.md`. Control positions are
electrical fractions under A5, and default trimmers are uncalibrated midpoints.
Open output jacks add no element; their sleeves are common ground.

J27 tip, `eg2_trigger`, is normally fed by the keyboard's R80 output,
`keyboard_normal_trigger`, and continues to J20's normal. R193/D31 and
D27/R187/R186 operate Q22, whose collector drives the hold inverter and
C43 trigger-pulse path. VR34/C42, R190/R188/R189, D30 and D29 form the
hold logic. IC23 retains six distinct inverter halves. Its hold inverter
input printed 9 is pin 3, with output pin 4, under T13; the later 9 -> 8
pair stays distinct. Supply pins 14/7 are +15 V and ground, inferred from
the package and the positive-only logic around it, as in the reviewed builder.

IC22 retains all fourteen MC14007 array pins on D15's CD4007 proxy.
R180/R179 and VR33 set the attack current; R178/VR32 return the decay
path to the sustain wiper; the release track connects storage to pin 8.
C40's corrected drawing annotation is 6.8 uF tantalum. IC21 follows this
storage node to `eg2_vca`, the raw VCA envelope. Q21 and R181/R176/R182,
R184/R200/R183, C41 and D26 control the attack-to-decay changeover.

The drawing gives both release and sustain the number VR31. The typed
aliases `VR31.RELEASE` and `VR31.SUSTAIN` preserve that printed duplication
with the distinct 1MA and 10KB values. R169 is printed 43K in both early
scans; the reference uses 4.3k, an erratum the owner approved (D35) on the
manual's own figure of a 0 to 5 V sustain, and `SustainFeed::Printed43k`
keeps the printed value as the named alternative. The passive maximum with R168 2.7k,
the 10k sustain pot and R171/R172's 200k load is about 0.70 V for 43k,
or 4.93 V for 4.3k. That is the evidence for the erratum: page 2 specifies the sustain
as 0 to 5 V. No installed part has been measured; a recording of a real unit
at SUSTAIN 10 would confirm it.
Changing it would need the owner's approval as a deviation.

IC20.a produces sustain minus envelope through R170 to J23 REVERSE OUT,
`eg2_reverse`; IC20.b inverts it through R161 to `eg2_vcf`. That filter
normal has sustain cancelled and is distinct from the raw VCA envelope.
The grounded sleeves and the separate output nodes are retained.

Primary 1000 x 780 +300 +1980 and 1000 x 650 +300 +2680 show the array,
threshold, sustain and trigger networks; 850 x 730 +2190 +2520 shows the
VCF output. C43 .022 is explicit in 330 x 230 +680 +2900; T10 fixes the
reviewed C45 name. The printed IC23 input 9 is in 520 x 230 +880 +2730;
its actual 3 -> 4 package pair follows the cached CD4069UB sheet's diagram.
R169 is in 160 x 120 +390 +2540; the alternative scan page 4 at 300 dpi,
800 x 600 +770 +4880, also retains 43K. Its C43 glyph is less legible
in 1000 x 700 +900 +5470; the clear primary reading and review take precedence.

The table has 56 records: 55 main-board electrical parts and one J27 normal.
IC22's six MOS devices and IC23's six inverters each count as one physical
package; IC20.a/b are one uPC4558. C40 accounts for the second 6.8 uF
tantalum and C42 another of twelve 10 uF electrolytics. Two 2MA and two
1MA time tracks and the fourth rotary 10KB track agree with the list.
R188 is one of the seven solid 10M parts. The list omits the carbon R169
and cannot choose its alternative. The inventory crops are the same page
11 regions recorded in `eg1.md` and `hp.md`.

`filter_side_tables_match_code_and_netlist_part_for_part` checks this generated
table and every emitted element. The literal mapping in
`reviewed_filter_vca_envelope_mg_elements_and_typed_parts_are_bijective` consumes
all 232 reviewed elements of these sections, including two expansions of Mori's
chip definition, and the two added T4 loads; every difference is named.
`filter_equivalence_rejects_changed_values_nodes_models_missing_and_extra_parts`
checks that the mapping rejects mutations.
`filter_inventory_classes_and_package_pins_match_sources` checks literal drawing
values, the covered inventory classes and package pins;
`review_fixes_rank_alternatives_and_open_readings_remain_explicit` checks the
fixes, alternatives and normals. Under D12 the aggregate inventory omits carbon
resistors and Mylar capacitors, so it cannot certify all values by designator.

`each_filter_side_section_and_all_twelve_voice_sections_converge_for_five_ms`
checks each of these six sections alone and all six with the pitch side. These
runs used ngspice 47 on omarchy, 25 C, ideal +15 V, -15 V and +18 V rails,
Gear order 2 and default tolerances. They start from an operating point, allow
1 ms before the gate or current kick, and finish the full 5 ms at a maximum
2 us step. Finite vectors, every output, rails, and complete time coverage are
required. This is a transcription convergence check; calibration, full envelope
timing, settling for a reference note and filter frequency ranges remain later
work. Cache directories are named by `MS20_FILTERS_CACHE`; the complete deck,
analyses, ngspice version and machine determine each key.

<!-- generated eg2 parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R193 | 220 kohm | vp, eg2_trigger_pullup |  |  |
| R187 | 100 kohm | eg2_trigger_diode, eg2_trigger_base |  |  |
| R186 | 33 kohm | eg2_trigger_base, 0 |  |  |
| R185 | 10 kohm | vp, eg2_trigger_collector |  |  |
| D31 | D1S1555 | eg2_trigger_pullup, eg2_trigger |  |  |
| D27 | D1S1555 | eg2_trigger_pullup, eg2_trigger_diode |  |  |
| Q22 | Q2SC1685S | eg2_trigger_collector, eg2_trigger_base, 0 | 2,3,1 |  |
| IC23.a | CD4069 | eg2_trigger_collector, eg2_hold_charge, vp, 0 | 1,2,14,7 |  |
| IC23.b | CD4069 | eg2_hold_first_gate, eg2_hold_first_drive, vp, 0 | 3,4,14,7 | Hold inverter input printed 9, actual package pin 3 (output 4), T13; later inverter retains 9 -> 8. |
| IC23.c | CD4069 | eg2_hold_second_gate, eg2_hold_logic, vp, 0 | 5,6,14,7 |  |
| IC23.d | CD4069 | eg2_hold_logic, eg2_decay_gate, vp, 0 | 9,8,14,7 |  |
| IC23.e | CD4069 | eg2_attack_gate_input, eg2_attack_gate, vp, 0 | 11,10,14,7 |  |
| IC23.f | CD4069 | eg2_trigger_pulse, eg2_trigger_pulse_inverted, vp, 0 | 13,12,14,7 |  |
| VR34 | 2e6 ohm A; rheostat fraction 0 | eg2_hold_charge, eg2_hold_cap |  | Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical. |
| C42 | 10 uF | eg2_hold_cap, 0 |  |  |
| D30 | D1S1555 | eg2_hold_cap, eg2_hold_charge |  |  |
| D28 | D1S1555 | eg2_trigger_ac, eg2_trigger_pulse |  |  |
| D29 | D1S1555 | eg2_hold_second_gate, eg2_trigger_pulse_inverted |  |  |
| R190 | 1 Mohm | eg2_hold_cap, eg2_hold_first_gate |  |  |
| R188 | 10 Mohm | eg2_hold_first_gate, eg2_hold_logic |  |  |
| R189 | 100 kohm | eg2_hold_first_drive, eg2_hold_second_gate |  |  |
| C43 | 22 nF | eg2_trigger_collector, eg2_trigger_ac |  | Printed C43 .022; reviewed C45 designator corrected under T10. |
| R191 | 1 Mohm | eg2_trigger_ac, 0 |  |  |
| R192 | 1 Mohm | eg2_trigger_pulse, 0 |  |  |
| R180 | 470 ohm | vp, eg2_attack_reference |  |  |
| R179 | 680 ohm | eg2_attack_reference, 0 |  |  |
| VR33 | 2e6 ohm A; rheostat fraction 0 | eg2_attack_reference, eg2_attack_terminal |  | Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical. |
| R169 | 4.3 kohm | vp, eg2_sustain_top |  | Printed 43K in both early scans; 4.3k by erratum (owner, D35): the manual's 0 to 5 V sustain needs it (43K reaches about 0.7 V). 43K kept as SustainFeed::Printed43k. |
| R168 | 2.7 kohm | eg2_sustain_top, 0 |  |  |
| VR31.SUSTAIN | 1e4 ohm B; fraction 0 | eg2_sustain_top, eg2_sustain_wiper, 0 |  | Printed VR31 10KB duplicates the release track number; SUSTAIN is a stated alias, not a renumbering. |
| R178 | 1 kohm | eg2_decay_source, eg2_decay_top |  |  |
| VR32 | 1e6 ohm A; rheostat fraction 0 | eg2_decay_top, eg2_sustain_wiper |  | Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical. |
| VR31.RELEASE | 1e6 ohm A; rheostat fraction 0 | eg2_env, eg2_release_sink |  | Printed VR31 1MA duplicates the sustain pot number; RELEASE is a stated alias, not a renumbering. |
| C40 | 6.8 uF | eg2_env, 0 |  | 6.8 uF / 16 V tantalum, the corrected annotation on the OLD drawing, not its crossed-out value. |
| IC22 | CD4007 | vp, vp, eg2_decay_gate, eg2_decay_source, eg2_shared, eg2_hold_logic, 0, eg2_release_sink, eg2_shared, eg2_attack_gate, eg2_attack_terminal, eg2_env, vp, vp | 1,2,3,4,5,6,7,8,9,10,11,12,13,14 |  |
| IC21 | OATL081 | eg2_env, eg2_vca, eg2_vca, vp, vn | 3,2,6,7,4 |  |
| Q21 | Q2SC1685S | eg2_comparator_collector, eg2_comparator_base, 0 | 2,3,1 |  |
| R181 | 43 kohm | eg2_vca, eg2_comparator_base |  |  |
| R176 | 150 kohm | eg2_comparator_base, vn |  |  |
| R182 | 100 kohm | eg2_comparator_base, eg2_attack_gate |  |  |
| R184 | 100 kohm | vp, eg2_comparator_collector |  |  |
| R200 | 47 kohm | eg2_comparator_collector, eg2_c41_top |  |  |
| R183 | 100 kohm | eg2_c41_top, eg2_attack_gate_input |  |  |
| C41 | 3.3 nF | eg2_c41_top, eg2_decay_gate |  |  |
| D26 | D1S1555 | eg2_c41_top, eg2_decay_gate |  |  |
| IC20.a | OA4558 | eg2_positive, eg2_sum, eg2_reverse_drive, vp, vn | 3,2,1,8,4 |  |
| IC20.b | OA4558 | 0, eg2_vcf_sum, eg2_vcf_drive, vp, vn | 5,6,7,8,4 |  |
| R171 | 100 kohm | eg2_sustain_wiper, eg2_positive |  |  |
| R172 | 100 kohm | eg2_positive, 0 |  |  |
| R177 | 100 kohm | eg2_vca, eg2_sum |  |  |
| R173 | 100 kohm | eg2_reverse_drive, eg2_sum |  |  |
| R174 | 10 kohm | eg2_reverse_drive, eg2_vcf_sum |  |  |
| R175 | 10 kohm | eg2_vcf_drive, eg2_vcf_sum |  |  |
| R161 | 1 kohm | eg2_vcf_drive, eg2_vcf |  |  |
| R170 | 1 kohm | eg2_reverse_drive, eg2_reverse |  |  |
| J27.normal | 0.1 ohm | keyboard_normal_trigger, eg2_trigger |  |  |
<!-- end generated eg2 parts -->
