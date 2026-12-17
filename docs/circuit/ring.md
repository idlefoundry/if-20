# Ring modulator

The source is service PDF page 4, KLM-127 OLD PRODUCTION, rendered at 300 dpi.
Coordinates below give width x height +x +y on the primary scan. The independent
review is `review/transcription-r1-pitch.md`; the builders it checked are at
`2c66ae6`. Device cards are the typed D15 models, with their limits in
`components.md`. Positions are electrical fractions under A5; defaults are
uncalibrated. Open output jacks add no element; their tip and sleeve nodes are
identified below. The generated table lists the electrically used terminals.

D1 takes VCO1's comparator output `pulse_drive` to the ring B input, with
R3 returning it to ground. D8 similarly takes `vco2_comparator` to ring A,
returned by R68. The four IC1 NAND gates implement exclusive OR. The first
gate (pins 9/8 to 10) drives the two middle gates; pins 12/13 to 11 combine
it with A, and pins 1/2 to 3 combine it with B. Those two results enter
pins 5/6 to 4. R65, R66 to -15 V, and R67 to ground centre and attenuate
the logic output at `ring_wave`, SW-4's first signal contact.

Crop 850 x 400 +2880 +1740 shows the network; crop
700 x 650 +3060 +1380 establishes its connection to SW-4. IC1's supply
pins are absent from the drawing. Pins 14/7 are inferred as +15 V/ground,
as in the reviewed builder. The finite buffered CMOS proxy is D15's
CD4011, with the device model's stated confidence limits. There is no
ideal analogue multiplier. Its input diodes and output divider remain
connected in every selector position.

The table has eleven electrical instances: five resistors, two diodes and
four gates of one physical IC1. The parts list gives one uPD4011 C and
thirty-three 1S-1555 diodes instrument-wide; it does not list the five
carbon resistors. The table's four gates are not four inventory chips.
Their pin order is tested literally, alongside the model change D15 and
traceability fix T12. Inventory crops are in `keyboard.md`.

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

<!-- generated ring parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| D1 | D1S1555 | pulse_drive, ring_ring_b |  |  |
| D8 | D1S1555 | vco2_comparator, ring_ring_a |  |  |
| R3 | 100 kohm | ring_ring_b, 0 |  |  |
| R68 | 100 kohm | ring_ring_a, 0 |  |  |
| IC1.a | CD4011 | ring_ring_a, ring_ring_b, ring_ring_first, vp, 0 | 9,8,10,14,7 | 4011 gate; undrawn supply pins 14/7 inferred as +15 V/ground; finite D15 buffered CMOS proxy. |
| IC1.b | CD4011 | ring_ring_first, ring_ring_a, ring_ring_upper, vp, 0 | 12,13,11,14,7 | 4011 gate; undrawn supply pins 14/7 inferred as +15 V/ground; finite D15 buffered CMOS proxy. |
| IC1.c | CD4011 | ring_ring_b, ring_ring_first, ring_ring_lower, vp, 0 | 1,2,3,14,7 | 4011 gate; undrawn supply pins 14/7 inferred as +15 V/ground; finite D15 buffered CMOS proxy. |
| IC1.d | CD4011 | ring_ring_lower, ring_ring_upper, ring_ring_logic, vp, 0 | 5,6,4,14,7 | 4011 gate; undrawn supply pins 14/7 inferred as +15 V/ground; finite D15 buffered CMOS proxy. |
| R65 | 47 kohm | ring_ring_logic, ring_wave |  |  |
| R66 | 100 kohm | ring_wave, vn |  |  |
| R67 | 4.7 kohm | ring_wave, 0 |  |  |
<!-- end generated ring parts -->
