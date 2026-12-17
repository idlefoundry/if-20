# VCA, volume and main output

The source is `Korg_MS-20_Service_Manual.pdf` page 4, KLM-127 OLD
PRODUCTION, rendered at 300 dpi. Crop coordinates below are width x height
+x +y on that render, unless another source or rotation is stated. The reviewed
builders are at `2c66ae6`; findings are in
`review/transcription-r2-filters-vca-eg.md`. Device cards are D15's typed
models, with their confidence limits in `components.md`. Control positions are
electrical fractions under A5, and default trimmers are uncalibrated midpoints.
Open output jacks add no element; their sleeves are common ground.

R123 feeds the low-pass output into Q19's collector, with R121 to ground.
Its emitter goes to R120 and the negative terminal of C35; C35's positive
terminal reaches IC11.b's summing input. The base receives the envelope's
control current through a single rank-selected resistor. Green and Blue fit
R124 1M only; Orange and Yellow fit R126 680K only. The default retains the
reviewed Green/Blue branch. `parts_for_rank` preserves the other documented
branch, while D15's Q2SC945 card remains a proxy for the selected colour rank.

R125 receives the raw `eg2_vca` envelope, and R122 returns that control node
to ground. D22's anode is J22 tip, `initial`. J22 has a grounded sleeve and
no drawn normal contact; T7/D18 remove the archive's grounded normal. No
INITIAL GAIN knob or numerical anchor is added.

IC11.b's output has R118/C34 feedback and C33 coupling through R119 to the
unlabelled volume track. Its wiper is both J35 SIGNAL OUT and TO PHONES,
`signal_output`. T4/D17 include KLM-128 R42 and R47, each 4.7k into virtual
ground, as its permanent load. The rest of the phones amplifier is outside
the reference scope. The approximation neglects its finite summing-node
impedance. The 10kA volume value and taper are an inference from the single
Printed 10KA inventory entry, not printed beside this track. Its alias
`VOLUME_UNNUMBERED` says so, and its fraction stays electrical under A5.
No external instrument load is imposed on SIGNAL OUT.

Primary 900 x 600 +4000 +2140 shows Q19, all three capacitor polarities,
the two jacks and the wiper's phones connection. The rank table is
600 x 400 +2940 +2730. KLM-128 page 6 crop 1000 x 550 +1430 +1170 shows
R42 and R47 at IC5's two negative inputs; review r3 independently agrees.
T12 removes the archive's 0 V phones-port alias and records the direct wiper
connection. It also records C35's drawn polarity, reversing the old non-polar
line's terminal order without changing ideal capacitance. Q19's package
C2/B3/E1 is read from the reused NEC 2SC945 sheet, page 1 at 150 dpi,
550 x 800 +700 +600 in `~/.cache/808-sources/datasheets/nec_2SC945.pdf`,
identified by the TR-808's source manifest and cited by D15.

The table has seventeen parts: fifteen in the main VCA/output including its
one fitted rank resistor and volume pot, plus the two KLM-128 load resistors.
Nine main-board fixed resistors are drawn, with exactly one of R124/R126
unfitted. The selected 2SC945 uses the list's single special-selected package.
C33 uses one of six 1 uF / 50 V electrolytics, C35 another of twelve 10 uF
and C34 one of five 100 pF ceramic capacitors. IC11.b shares the package
with the low-pass buffer. The inventory crops are page 11,
1000 x 800 +990 +440, 750 x 720 +250 +1900 and
750 x 650 +250 +2540. The manual's 3.5k output-impedance specification is
still unexplained by the carryover audit; this short test does not settle it.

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

<!-- generated vca parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| R123 | 6.2 kohm | lp_out, vca_collector |  |  |
| R121 | 220 ohm | vca_collector, 0 |  |  |
| Q19 | Q2SC945 | vca_collector, vca_base, vca_emitter | 2,3,1 | 2SC945 special selected; model is not a fit to the original colour rank. C2 B3 E1 from the reused NEC data sheet. |
| IC11.b | OA4558 | 0, vca_sum, vca_output_drive, vp, vn | 5,6,7,8,4 |  |
| D22 | D1S1555 | initial, vca_control |  | J22 tip has no normal contact on the drawing, D18/T7; sleeve is grounded. |
| R124 | 1 Mohm | vca_control, vca_base |  | Only one resistor is fitted, as Q19's colour-rank table specifies. |
| R125 | 100 kohm | eg2_vca, vca_control |  |  |
| R122 | 1 Mohm | vca_control, 0 |  |  |
| R120 | 100 kohm | vca_emitter, 0 |  |  |
| C35 | 10 uF | vca_sum, vca_emitter |  | Positive at the IC11.b summing input, as drawn; the reviewed non-polar line used the reverse terminal order, T12. |
| R118 | 180 kohm | vca_output_drive, vca_sum |  |  |
| C34 | 100 pF | vca_output_drive, vca_sum |  |  |
| C33 | 1 uF | vca_output_drive, vca_output_terminal |  |  |
| R119 | 1 kohm | vca_output_terminal, vca_volume_top |  |  |
| VOLUME_UNNUMBERED | 1e4 ohm A; fraction 0.5 | vca_volume_top, signal_output, 0 |  | No designator, value or taper is printed here. 10kA is inferred from the single Printed 10KA inventory entry; fraction is electrical (A5). |
| R42 | 4.7 kohm | signal_output, 0 |  | KLM-128 IC5 input resistor, its summing terminal approximated by virtual ground under D17; amplifier outside the reference scope. |
| R47 | 4.7 kohm | signal_output, 0 |  | KLM-128 IC5 input resistor, its summing terminal approximated by virtual ground under D17; amplifier outside the reference scope. |
<!-- end generated vca parts -->
