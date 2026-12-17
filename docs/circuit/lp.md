# Low-pass filter

The source is `Korg_MS-20_Service_Manual.pdf` page 4, KLM-127 OLD
PRODUCTION, rendered at 300 dpi. Crop coordinates below are width x height
+x +y on that render, unless another source or rotation is stated. The reviewed
builders are at `2c66ae6`; findings are in
`review/transcription-r2-filters-vca-eg.md`. Device cards are D15's typed
models, with their confidence limits in `components.md`. Control positions are
electrical fractions under A5, and default trimmers are uncalibrated midpoints.
Open output jacks add no element; their sleeves are common ground.

IC10's input at pin 3 is the R108/R109 junction, `lp_input`. Pin 5 has
C28 to ground. C29 couples pin 4 to the peak network, returned through R113
and C30 to VR22's wiper. IC11.a buffers pin 7; R117 and antiparallel D20/D21
form its clipped feedback. C31 and R116 provide the series return, and C32
couples its output to `lp_out`, the VCA input. R127 parallels the peak pot's
upper segment. IC10 uses the single shared `filter_negative` rail owned by
`hp.md`. Its eleven Mori internal parts use the IC10 namespace and the same
topology described there, without an emitter anchor.

IC12.b sums VR21's cutoff, VR8's FC ADJ trim, VR24's envelope depth and
VR23's total-modulation depth at its positive input. J21 tip is `lp_eg`,
with the drawn `eg2_vcf` normal. The cutoff and trim span the two rails;
increasing their electrical fractions makes the control voltage more positive.
The isolated bench adds R110/C25 once and supplies a 1 mV, 500 Hz sine at
`lp_input`.

Crops 1000 x 680 +3590 +1990 and 1000 x 750 +3560 +2630 show the core,
clipped buffer, controls and jack. T12 names IC11.a, IC12.b, D20/D21 and VR8,
and replaces the hidden 1 milliohm pin 3 wire with the input node itself.
D20's anode is the amplifier negative input; D21's anode is its output.
R127 is the review's most likely 2.2K reading; its K is obscured by C32 in
110 x 150 +3990 +2160. It stays an open reading, not an inventory-certified
carbon value.

The table has 41 records: 29 external filter parts including IC10's package,
one J21 normal and eleven chip internals. C32 uses the second of two 33 uF
electrolytics and C31 another of twelve 10 uF electrolytics. VR22 is another
of four rotary 10KB tracks, VR23/VR24 another two 100KA tracks, and VR8
another semi-fixed 100KB track. The second inventory 100KA row conflicts
with the drawn VR21 100KB label; its drawing label wins. The inventory's
source crops and the shared rail's accounting are in `hp.md`.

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

<!-- generated lp parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R115 | 15 kohm | filter_negative, lp_p2 |  |  |
| R112 | 220 ohm | lp_p2, 0 |  |  |
| IC10 | Korg35 package; its internal typed parts follow | lp_fc, lp_p2, lp_input, lp_p4, lp_p5, filter_negative, lp_buffer, vp | 1,2,3,4,5,6,7,8 | Mori's R1 to R6 and Q1 to Q5 retain the IC10 instance namespace. Pin 3 is wired directly to the input, T12. |
| C28 | 1 nF | lp_p5, 0 |  |  |
| C29 | 3.3 nF | lp_p4, lp_feedback |  |  |
| R111 | 220 ohm | lp_feedback, 0 |  |  |
| R113 | 5.6 kohm | lp_feedback, lp_peak_wiper |  |  |
| C30 | 1 nF | lp_feedback, lp_peak_wiper |  |  |
| IC11.a | OA4558 | lp_buffer, lp_negative, lp_gain_output, vp, vn | 3,2,1,8,4 |  |
| R117 | 270 kohm | lp_gain_output, lp_negative |  |  |
| D21 | D1S1555 | lp_gain_output, lp_negative |  |  |
| D20 | D1S1555 | lp_negative, lp_gain_output |  |  |
| C31 | 10 uF | lp_negative, lp_gain_ground |  |  |
| R116 | 4.7 kohm | lp_gain_ground, 0 |  |  |
| C32 | 33 uF | lp_gain_output, lp_out |  |  |
| R127 | 2.2 kohm | lp_out, lp_peak_wiper |  | Most likely 2.2K, with K obscured by C32; unresolved reading in review r2, not a parts-list proof. |
| VR22 | 1e4 ohm B; fraction 0 | lp_out, lp_peak_wiper, 0 |  |  |
| R94 | 100 kohm | lp_fc, lp_control_minus |  |  |
| R95 | 10 kohm | lp_sum, 0 |  |  |
| R97 | 4.7 kohm | lp_control_minus, 0 |  |  |
| IC12.b | OA4558 | lp_sum, lp_control_minus, lp_fc, vp, vn | 5,6,7,8,4 |  |
| VR21 | 1e5 ohm B; fraction 0.5 | vp, lp_cutoff_wiper, vn |  |  |
| R129 | 470 kohm | lp_cutoff_wiper, lp_sum |  |  |
| VR8 | 1e5 ohm; fraction 0.5 | vp, lp_trim_wiper, vn |  |  |
| R128 | 1 Mohm | lp_trim_wiper, lp_sum |  |  |
| VR24 | 1e5 ohm A; fraction 0 | lp_eg, lp_eg_wiper, 0 |  |  |
| R130 | 100 kohm | lp_eg_wiper, lp_sum |  |  |
| VR23 | 1e5 ohm A; fraction 0 | to_vcf, lp_mg_wiper, 0 |  |  |
| R131 | 100 kohm | lp_mg_wiper, lp_sum |  |  |
| J21.normal | 0.1 ohm | eg2_vcf, lp_eg |  | Drawn EG2 TO VCF normal; 0.1 ohm contact under D16/T12. |
| IC10.R1 | 47 kohm | lp_fc, lp_ic10_b1 |  |  |
| IC10.R2 | 680 ohm | lp_ic10_b1, lp_p2 |  |  |
| IC10.R3 | 470 kohm | vp, lp_ic10_bias |  |  |
| IC10.Q1 | Q2SC1623 | lp_ic10_b1, lp_ic10_bias, lp_ic10_unused_emitter |  | Mori leaves the emitter open. No numerical anchor; generic device under D15. Internal package pins are not given. |
| IC10.Q2 | Q2SC1623 | lp_input, lp_ic10_bias, lp_p4 |  |  |
| IC10.Q3 | Q2SC1623 | lp_p4, lp_ic10_bias, lp_p5 |  |  |
| IC10.R4 | 10 kohm | vp, lp_ic10_drain |  |  |
| IC10.Q4 | J2SK94 | lp_ic10_drain, lp_p5, lp_ic10_source |  | Printed Q4 is an N-channel 2SK94; drain, gate, source. Device model is data-sheet derived under D15. |
| IC10.Q5 | Q2SA812 | lp_buffer, lp_ic10_drain, vp |  | PNP emitter at pin 8, collector at pin 7; generic device under D15. Internal package pins are not given. |
| IC10.R5 | 820 ohm | lp_ic10_source, lp_buffer |  |  |
| IC10.R6 | 10 kohm | lp_ic10_source, filter_negative |  |  |
<!-- end generated lp parts -->
