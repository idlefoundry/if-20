# EG1 delay, attack, release and distribution

The source is `Korg_MS-20_Service_Manual.pdf` page 4, KLM-127 OLD
PRODUCTION, rendered at 300 dpi. Crop coordinates below are width x height
+x +y on that render, unless another source or rotation is stated. The reviewed
builders are at `2c66ae6`; findings are in
`review/transcription-r2-filters-vca-eg.md`. Device cards are D15's typed
models, with their confidence limits in `components.md`. Control positions are
electrical fractions under A5, and default trimmers are uncalibrated midpoints.
Open output jacks add no element; their sleeves are common ground.

J20 tip is the S-trigger `eg1_trigger`; its normal is J27's tip line,
`eg2_trigger`. R158 and D24 form the trigger pull-up; D23 and R157/R156
operate Q20. Its collector charges C39 through VR27 and R194. D25 permits
rapid reset. R167 and R166 feed and regenerate the IC19 MC14007 array's
first two inverter pairs. All fourteen array pins are recorded, including
its joined pins 1/5/10 and 3/8/13, on D15's native CD4007 proxy.

The last MOS pair alternately charges and discharges C38 through the attack
and release tracks. R159/R160 supply the release reference. IC18.a follows
the stored envelope; R164/R165 halve that signal for J11 REVERSE OUT,
`eg1_reverse`. IC18.b inverts it through R163/R162 to `eg1_negative`.
The drawing names TL082, so both halves use D15's OATL082 card rather than
the reviewed TL081 macro. Their supply pins are 8/4; shared package coupling
is not part of the proxy.

KLM-128 has three separate loaded branches from `eg1_negative`:
R1/R2 feed `eg1_vco`, R19/R18 feed J12 tip `eg1_j12`, and R20/R21 feed
`eg1_mvca`. The latter two dividers return to +15 V, while the VCO branch
returns to ground. Their intended printed levels are -5 to 0 V for the VCO
branch, 0 to +5 V for J12 and the modulation VCA branch, and +5 to 0 V for
J11. These are source descriptions, not timing or level acceptance claims.
J15's wiring belongs to the modulation VCA; no normal is added here (D18).

Primary crops 1000 x 760 +1320 +2430 and 850 x 730 +2190 +2520 show the
trigger, timing, array pins, outputs and their return paths. KLM-128 page 6,
650 x 550 +3130 +570, shows the six distribution resistors, with the
independent r3 review as a cross-check. C38 is 3.3 uF / 16 V tantalum; C39
is 6.8 uF / 16 V tantalum. The rheostats use their printed 2MA totals and
0.1 ohm minima under A5/D16/T12, not a new taper law.

The table has 32 records: 25 main-board electrical parts, six distribution
resistors and one J20 normal. IC19's six MOS devices are one package, and
IC18's two halves are one TL082 package. The aggregate inventory's single
3.3 uF tantalum is C38; one of its two 6.8 uF tantalums is C39. This section
uses three of six 2MA tracks. The three metal-film 1k and three metal-film
2k entries are the oval R1/R19/R159 and R2/R18/R160; distribution R20 is
the one listed 10k metal-film resistor and R21 one of two listed 20k.
R162 15k and R163 20k match the remaining class values, but the list has
no per-designator certification. Inventory crops are page 11,
750 x 800 +250 +440, 750 x 720 +250 +1900 and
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

<!-- generated eg1 parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R158 | 220 kohm | vp, eg1_trigger_pullup |  |  |
| D24 | D1S1555 | eg1_trigger_pullup, eg1_trigger |  |  |
| D23 | D1S1555 | eg1_trigger_pullup, eg1_trigger_diode |  |  |
| Q20 | Q2SC1685S | eg1_trigger_collector, eg1_trigger_base, 0 | 2,3,1 |  |
| R157 | 100 kohm | eg1_trigger_diode, eg1_trigger_base |  |  |
| R156 | 33 kohm | eg1_trigger_base, 0 |  |  |
| R155 | 2.2 kohm | vp, eg1_trigger_collector |  |  |
| VR27 | 2e6 ohm A; rheostat fraction 0 | eg1_trigger_collector, eg1_delay_cap_terminal |  | Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical. |
| D25 | D1S1555 | eg1_delay_cap_terminal, eg1_trigger_collector |  |  |
| R194 | 3.3 kohm | eg1_delay_cap_terminal, eg1_delay_cap |  |  |
| C39 | 6.8 uF | eg1_delay_cap, 0 |  |  |
| R167 | 1 Mohm | eg1_delay_cap_terminal, eg1_delay_gate |  |  |
| R166 | 10 Mohm | eg1_delay_gate, eg1_control |  |  |
| IC19 | CD4007 | eg1_control, vp, eg1_first, 0, eg1_control, eg1_delay_gate, 0, eg1_first, eg1_attack_terminal, eg1_control, eg1_release_terminal, eg1_env, eg1_first, vp | 1,2,3,4,5,6,7,8,9,10,11,12,13,14 |  |
| R159 | 1 kohm | vp, eg1_release_reference |  |  |
| R160 | 2 kohm | eg1_release_reference, 0 |  |  |
| VR29 | 2e6 ohm A; rheostat fraction 0 | eg1_release_reference, eg1_release_terminal |  | Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical. |
| VR28 | 2e6 ohm A; rheostat fraction 0 | eg1_attack_terminal, 0 |  | Two-terminal drawn variable track; 0.1 ohm minimum under D16/T12, fraction is electrical. |
| C38 | 3.3 uF | eg1_env, 0 |  | 3.3 uF / 16 V tantalum, parts list x1; reviewer calls it a generic C in the count table but confirms the tantalum inventory. |
| IC18.a | OATL082 | eg1_env, eg1_buffer, eg1_buffer, vp, vn | 3,2,1,8,4 |  |
| IC18.b | OATL082 | 0, eg1_negative_sum, eg1_negative, vp, vn | 5,6,7,8,4 |  |
| R163 | 20 kohm | eg1_buffer, eg1_negative_sum |  |  |
| R162 | 15 kohm | eg1_negative, eg1_negative_sum |  |  |
| R164 | 2.7 kohm | eg1_buffer, eg1_reverse |  |  |
| R165 | 2.7 kohm | eg1_reverse, 0 |  |  |
| J20.normal | 0.1 ohm | eg2_trigger, eg1_trigger |  | J20 normal is the J27 tip line, not an independent keyboard connection; D16/T12 contact. |
| R1 | 1 kohm | eg1_negative, eg1_vco |  |  |
| R2 | 2 kohm | eg1_vco, 0 |  |  |
| R19 | 1 kohm | eg1_negative, eg1_j12 |  |  |
| R18 | 2 kohm | vp, eg1_j12 |  |  |
| R20 | 10 kohm | eg1_negative, eg1_mvca |  |  |
| R21 | 20 kohm | vp, eg1_mvca |  |  |
<!-- end generated eg1 parts -->
