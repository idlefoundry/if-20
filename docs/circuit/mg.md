# Modulation generator

The source is `Korg_MS-20_Service_Manual.pdf` page 4, KLM-127 OLD
PRODUCTION, rendered at 300 dpi. Crop coordinates below are width x height
+x +y on that render, unless another source or rotation is stated. The reviewed
builders are at `2c66ae6`; findings are in
`review/transcription-r2-filters-vca-eg.md`. Device cards are D15's typed
models, with their confidence limits in `components.md`. Control positions are
electrical fractions under A5, and default trimmers are uncalibrated midpoints.
Open output jacks add no element; their sleeves are common ground.

IC14 integrates through C22. Q17 and Q18 are N-channel JFETs, switching
the rate feed to opposite ends of VR26; its wiper is the integrator's
negative input. Their gates receive opposite IC15 outputs through R151 and
R153. IC15.a is the Schmitt stage, with R149 input and R150 positive
feedback; IC15.b supplies the opposite square polarity. R147, VR25,
R148 and R154 control the charge/discharge current, while VR26 apportions
the resistance between the two directions.

R144 feeds J3 tip and the total-modulation normal as `mg_triangle`.
D14/R145/R146 feed J7 tip as `mg_pulse`. R152 drives LED1 from the
inverted square output to -15 V. The LED model is a generic electrical
load, with no optical-output claim. Q17/Q18's 2SK30A O rank is inferred
from the aggregate inventory, not printed at the parts; physical rank and
drain/source assignments need board evidence. R148 stays the printed
48 ohm value, not 47 ohm. VR25 is 10KB and VR26 is 1MB as drawn.

Crop 1000 x 770 +2400 +1900 shows the full network. LED1 is named and
its polarity visible in 500 x 260 +2950 +1860. Primary
200 x 150 +2830 +2420 and alternative page 4 at 300 dpi,
700 x 600 +5200 +4720, both print R148 48 ohm. T12 removes the archive's
`.ic` on the amplifier-driven triangle node. The test instead injects a
1 uA current pulse into `mg_integration_sum` after 1.02 ms, with 10 us
edges and a 10 us plateau. This selects a direction after the operating
point; it is a bench stimulus, not a printed part or a reference history.
`filter_benches_use_the_drawn_normals_shared_rail_and_current_kick` enforces
that stimulus and the absence of `.ic` and tightened tolerances.

The table has 21 parts: eleven fixed resistors, C22, D14, LED1, two JFETs,
three amplifier instances and two pots. IC15's halves are one uPC4558
package and IC14 is one TL081. Q17/Q18 use two of four O-rank inventory
entries; R151/R153 are two of seven solid 10M resistors; LED1 is one of
four GD4-203RD entries. VR25 uses one of four rotary 10KB tracks and
VR26 one of two ordinary 1MB tracks. C22's Mylar class is omitted from
the list under D12. Inventory crops are page 11,
1000 x 800 +1650 +440, 1000 x 800 +990 +1230 and
820 x 620 +990 +1900.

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
runs used ngspice 47 on the Linux workstation, 25 C, ideal +15 V, -15 V and +18 V rails,
Gear order 2 and default tolerances. They start from an operating point, allow
1 ms before the gate or current kick, and finish the full 5 ms at a maximum
2 us step. Finite vectors, every output, rails, and complete time coverage are
required. This is a transcription convergence check; calibration, full envelope
timing, settling for a reference note and filter frequency ranges remain later
work. Cache directories are named by `MS20_FILTERS_CACHE`; the complete deck,
analyses, ngspice version and machine determine each key.

<!-- generated mg parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| Q17 | J2SK30AO | mg_shape_top, mg_gate17, mg_rate_feed | 3,2,1 | N-channel JFET as drawn; 2SK30A O rank inferred from inventory, not printed at this part. |
| Q18 | J2SK30AO | mg_rate_feed, mg_gate18, mg_shape_bottom | 3,2,1 | N-channel JFET as drawn; 2SK30A O rank inferred from inventory, not printed at this part. |
| IC14 | OATL081 | 0, mg_integration_sum, mg_triangle_drive, vp, vn | 3,2,6,7,4 |  |
| IC15.a | OA4558 | mg_schmitt_plus, 0, mg_square_drive, vp, vn | 3,2,1,8,4 |  |
| IC15.b | OA4558 | 0, mg_square_drive, mg_inverted_square, vp, vn | 5,6,7,8,4 |  |
| VR26 | 1e6 ohm B; fraction 0.5 | mg_shape_top, mg_integration_sum, mg_shape_bottom |  |  |
| C22 | 100 nF | mg_integration_sum, mg_triangle_drive |  |  |
| R149 | 20 kohm | mg_triangle_drive, mg_schmitt_plus |  |  |
| R150 | 100 kohm | mg_square_drive, mg_schmitt_plus |  |  |
| R151 | 10 Mohm | mg_inverted_square, mg_gate17 |  |  |
| R153 | 10 Mohm | mg_square_drive, mg_gate18 |  |  |
| R147 | 2.2 kohm | mg_square_drive, mg_rate_high |  |  |
| VR25 | 1e4 ohm B; fraction 0.5 | mg_rate_high, mg_rate_wiper, mg_rate_low |  |  |
| R148 | 48 ohm | mg_rate_low, 0 |  | 48 ohm is printed in both scans, review r2. Non-standard value retained, not changed to 47 ohm. |
| R154 | 8.2 kohm | mg_rate_wiper, mg_rate_feed |  |  |
| R144 | 1 kohm | mg_triangle_drive, mg_triangle |  |  |
| D14 | D1S1555 | mg_square_drive, mg_pulse_diode |  |  |
| LED1 | DLED | mg_led_anode, vn |  | Printed GD4-203RD. Generic electrical LED law under D15; no optical claim. |
| R145 | 4.3 kohm | mg_pulse_diode, mg_pulse |  |  |
| R146 | 2.7 kohm | mg_pulse, 0 |  |  |
| R152 | 4.7 kohm | mg_inverted_square, mg_led_anode |  |  |
<!-- end generated mg parts -->
