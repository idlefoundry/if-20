# High-pass filter and the shared filter rail

The source is `Korg_MS-20_Service_Manual.pdf` page 4, KLM-127 OLD
PRODUCTION, rendered at 300 dpi. Crop coordinates below are width x height
+x +y on that render, unless another source or rotation is stated. The reviewed
builders are at `2c66ae6`; findings are in
`review/transcription-r2-filters-vca-eg.md`. Device cards are D15's typed
models, with their confidence limits in `components.md`. Control positions are
electrical fractions under A5, and default trimmers are uncalibrated midpoints.
Open output jacks add no element; their sleeves are common ground.

IC9's Korg35 pin 3 is grounded. The mixer reaches pin 5 through R100,
R104 and C15. C26 couples pin 4 into the peak feedback network; R106 and
C27 return that network to VR19's wiper. IC8.b buffers pin 7, with R99 and
antiparallel D9/D10 limiting its feedback voltage. C16 and R101 form its
series return to ground; C14 couples the output to `hp_out`. R108 and R109
attenuate and load this output into `lp_input`, retained even in the isolated
high-pass bench. The standalone input is a 1 mV, 500 Hz sine at `mixed`.

R110 and C25 belong to this section but supply both filters. C25's positive
terminal is ground; the negative terminal is `filter_negative`. Only R105,
R115 and the two Korg35 pin 6 connections take that shared rail. The low-pass
standalone bench adds this same pair once, without pretending it is duplicated
in the instrument.

IC12.a is noninverting. VR20, VR7, VR17 and VR18 enter its positive summing
node through their printed resistors. VR20 spans the rails and VR7 is the
100KB FC ADJ trimmer. J14 tip is `hp_eg`, normally fed by `eg2_vcf` through
the drawn switched contact. VR18's top is the total-modulation follower
`to_vcf`, not an imposed modulation waveform.

Primary crops 1000 x 540 +3550 +540, 1000 x 720 +3600 +850 and
1000 x 750 +3520 +1260 show the core, peak loop, IC12.a, jack and controls.
They confirm D9's anode at the amplifier output and D10's anode at its negative
input. T12 replaces the hidden 1 milliohm pin 3 wire by a direct ground,
names IC8.b and IC12.a with their package pins, and names VR7 and both diodes.
Contacts and pot endpoints retain the declared 0.1 ohm D16 convention.

IC9 is a package boundary record followed by eleven internal parts in its own
namespace. `IC9.R1` to `IC9.R6` and `IC9.Q1` to `IC9.Q5` are Mori's references,
not KLM-127 procurement parts. Mori's `KORG35.pdf` page 3 gives R1 47k,
R2 680 ohm, R3 470k, R4 10k, R5 820 ohm and R6 10k. Q1's collector meets
R1/R2; its base meets R3 and Q2/Q3 bases; its emitter is open. Q2 and Q3 join
pins 3, 4 and 5. The N-channel Q4 and PNP Q5 buffer pin 5 to pin 7.
The 300 dpi Q1 detail, 1000 x 800 +5270 +14400 rotated 90 degrees, shows its
open emitter; Q5 detail is 1000 x 800 +3740 +8500, also rotated 90 degrees.
Mori does not give physical pins for the internal bare devices; the chip's
eight numbered terminals are explicit. T12 removes both chips' numerical
emitter anchors: isolated and joined tests converge without them. No scan is
re-hosted. A6 retains the generic transistor and assumed reverse-beta limits.

The table has 47 records: 31 external filter parts including IC9's package,
two shared rail parts, two high-pass-to-low-pass load resistors, one J14 normal
and eleven chip internals. The inventory gives two Korg35 packages, not
separate counts of their encapsulated transistors. This section uses one of
two 33 uF electrolytics, one of twelve 10 uF electrolytics and the single
220 uF electrolytic. VR19 uses one of four rotary 10KB tracks; VR17/VR18
use two of the eight 100KA tracks; VR7 uses one of seven semi-fixed 100KB
tracks. The list prints a second 100KA row, probably B; the drawn VR20 100KB
wins, with the aggregate discrepancy left visible. Inventory crops are page
11, 1000 x 800 +1650 +440, 750 x 720 +250 +1900 and
750 x 650 +250 +2540.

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

<!-- generated hp parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R110 | 470 ohm | vn, filter_negative |  | Shared by IC9/IC10 pin 6 and R105/R115; instantiated once. |
| C25 | 220 uF | 0, filter_negative |  | 220 uF / 16 V, positive to ground; shared with LowPass. |
| R105 | 15 kohm | filter_negative, hp_p2 |  |  |
| R103 | 220 ohm | hp_p2, 0 |  |  |
| IC9 | Korg35 package; its internal typed parts follow | hp_fc, hp_p2, 0, hp_p4, hp_p5, filter_negative, hp_buffer, vp | 1,2,3,4,5,6,7,8 | Mori's R1 to R6 and Q1 to Q5 retain the IC9 instance namespace. Pin 3 is a direct ground, T12. |
| R100 | 20 kohm | mixed, hp_atten |  |  |
| R104 | 47 ohm | hp_atten, 0 |  |  |
| C15 | 1 nF | hp_atten, hp_p5 |  |  |
| C26 | 3.3 nF | hp_p4, hp_feedback |  |  |
| R107 | 220 ohm | hp_feedback, 0 |  |  |
| R106 | 5.6 kohm | hp_feedback, hp_peak_wiper |  |  |
| C27 | 1 nF | hp_feedback, hp_peak_wiper |  |  |
| IC8.b | OA4558 | hp_buffer, hp_negative, hp_gain_output, vp, vn | 5,6,7,8,4 |  |
| R99 | 270 kohm | hp_gain_output, hp_negative |  |  |
| D9 | D1S1555 | hp_gain_output, hp_negative |  |  |
| D10 | D1S1555 | hp_negative, hp_gain_output |  |  |
| C16 | 10 uF | hp_negative, hp_gain_ground |  |  |
| R101 | 4.7 kohm | hp_gain_ground, 0 |  |  |
| C14 | 33 uF | hp_gain_output, hp_out |  |  |
| R92 | 2.2 kohm | hp_out, hp_peak_wiper |  |  |
| VR19 | 1e4 ohm B; fraction 0 | hp_out, hp_peak_wiper, 0 |  |  |
| R93 | 100 kohm | hp_fc, hp_control_minus |  |  |
| R96 | 10 kohm | hp_sum, 0 |  |  |
| R98 | 4.7 kohm | hp_control_minus, 0 |  |  |
| IC12.a | OA4558 | hp_sum, hp_control_minus, hp_fc, vp, vn | 3,2,1,8,4 |  |
| VR20 | 1e5 ohm B; fraction 0.5 | vp, hp_cutoff_wiper, vn |  |  |
| R91 | 470 kohm | hp_cutoff_wiper, hp_sum |  |  |
| VR7 | 1e5 ohm; fraction 0.5 | vp, hp_trim_wiper, vn |  |  |
| R76 | 1 Mohm | hp_trim_wiper, hp_sum |  |  |
| VR17 | 1e5 ohm A; fraction 0 | hp_eg, hp_eg_wiper, 0 |  |  |
| R78 | 100 kohm | hp_eg_wiper, hp_sum |  |  |
| VR18 | 1e5 ohm A; fraction 0 | to_vcf, hp_mg_wiper, 0 |  |  |
| R79 | 100 kohm | hp_mg_wiper, hp_sum |  |  |
| J14.normal | 0.1 ohm | eg2_vcf, hp_eg |  | Drawn EG2 TO VCF normal; 0.1 ohm contact under D16/T12. |
| R108 | 2.2 kohm | hp_out, lp_input |  |  |
| R109 | 47 ohm | lp_input, 0 |  |  |
| IC9.R1 | 47 kohm | hp_fc, hp_ic9_b1 |  |  |
| IC9.R2 | 680 ohm | hp_ic9_b1, hp_p2 |  |  |
| IC9.R3 | 470 kohm | vp, hp_ic9_bias |  |  |
| IC9.Q1 | Q2SC1623 | hp_ic9_b1, hp_ic9_bias, hp_ic9_unused_emitter |  | Mori leaves the emitter open. No numerical anchor; generic device under D15. Internal package pins are not given. |
| IC9.Q2 | Q2SC1623 | 0, hp_ic9_bias, hp_p4 |  |  |
| IC9.Q3 | Q2SC1623 | hp_p4, hp_ic9_bias, hp_p5 |  |  |
| IC9.R4 | 10 kohm | vp, hp_ic9_drain |  |  |
| IC9.Q4 | J2SK94 | hp_ic9_drain, hp_p5, hp_ic9_source |  | Printed Q4 is an N-channel 2SK94; drain, gate, source. Device model is data-sheet derived under D15. |
| IC9.Q5 | Q2SA812 | hp_buffer, hp_ic9_drain, vp |  | PNP emitter at pin 8, collector at pin 7; generic device under D15. Internal package pins are not given. |
| IC9.R5 | 820 ohm | hp_ic9_source, hp_buffer |  |  |
| IC9.R6 | 10 kohm | hp_ic9_source, filter_negative |  |  |
<!-- end generated hp parts -->
