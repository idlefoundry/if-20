# Waveform selectors and mixer

The source is service PDF page 4, KLM-127 OLD PRODUCTION, rendered at 300 dpi.
Coordinates below give width x height +x +y on the primary scan. The independent
review is `review/transcription-r1-pitch.md`; the builders it checked are at
`2c66ae6`. Device cards are the typed D15 models, with their limits in
`components.md`. Positions are electrical fractions under A5; defaults are
uncalibrated. Open output jacks add no element; their tip and sleeve nodes are
identified below. The generated table lists the electrically used terminals.

SW-1's contacts are white noise, pulse, saw and triangle from top to bottom.
The selected contact feeds VR13's top; its wiper drives R75 into IC8.a's
negative input. SW-4's left contacts are ring, pulse, square and saw.
Pulse and square share the attenuated IC6.a output. Its right common is
ground; contacts one and three ground IC6.a's reference, while contacts
two and four are open. The signal common feeds VR14's top and its wiper
feeds R77. This reading gives the specified four distinct waveform choices;
review U5 retains the ambiguous wiper arrow at position two visibly.

Both level tracks are 100k; VR13 is A and VR14 B on the drawing, retained
as labels under A5. J13's tip `ext_signal` enters through R90 and its
switched normal and sleeve are ground. IC8.a's feedback is R73 100k,
and its positive input returns through R74 33k. The output is `mixed`.
All unselected VCO shapers and the ring network keep their native loads.

T8 corrects the resistor's name to R77, not a duplicate R72. Primary
crop 560 x 760 +3450 +1060 and the overlapping
700 x 650 +3060 +1380 show R77, R73 and IC8; alternative
900 x 700 +6600 +3200 agrees. Primary 240 x 160 +3540 +1680 and
alternative 330 x 250 +6900 +3400 show R75/R73's wire crossing the
R90/IC8 pin 2 wire without a dot. They are read as one junction, review
F6: otherwise the amplifier loses negative feedback. This accepted
functional reading is recorded explicitly; no resistance is changed.
SW-1 itself is in primary 500 x 550 +3290 +650, and SW-4 in
380 x 330 +3250 +1460, alternative 900 x 700 +5900 +2800.

The default table has eleven parts: five resistors, two level tracks,
IC8.a, two selected waveform contacts and J13's normal. Ring and square
add SW-4's reference contact, without removing any comparator or ring
part. T12 names every contact and uses D16's 0.1 ohm convention. The
parts list's four rotary switches include SW-1 and SW-4; the VCO range
switches account for the other two. IC8.a is one half of a uPC4558
package whose other half belongs elsewhere. The list prints 100KA
rotary entries twice, with counts eight and four, rather than an
ordinary 100KB class; it therefore cannot certify VR14's B taper.
The drawing is the source of that label. Carbon resistor values rest
on the drawing and independent review under D12. Inventory crops are
in `keyboard.md`.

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

<!-- generated mixer parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| SW-1.signal | 0.1 ohm | vco1_saw_wave, wave1 |  | Printed SW-1; top to bottom noise/pulse/saw/triangle. Contact 0.1 ohm under D16/T12. |
| SW-4.signal | 0.1 ohm | vco2_saw, wave2 |  | Left pole ring/pulse/square/saw; saw/saw2 are one drawn wire, no zero-volt helper source (T12). |
| VR13 | 1e5 ohm A; fraction 1 | wave1, mixer_mix1, 0 |  |  |
| VR14 | 1e5 ohm B; fraction 1 | wave2, mixer_mix2, 0 |  |  |
| R75 | 100 kohm | mixer_mix1, mixer_mix_sum |  |  |
| R77 | 100 kohm | mixer_mix2, mixer_mix_sum |  | T8: R77, not a duplicate R72; both scans agree. |
| R90 | 100 kohm | ext_signal, mixer_mix_sum |  |  |
| R73 | 100 kohm | mixed, mixer_mix_sum |  | R75/R73 cross the R90/IC8 pin 2 wire without a dot; read as a junction for negative feedback, review F6. |
| R74 | 33 kohm | mixer_mix_plus, 0 |  |  |
| IC8.a | OA4558 | mixer_mix_plus, mixer_mix_sum, mixed, vp, vn | 3,2,1,8,4 |  |
| J13.normal | 0.1 ohm | 0, ext_signal |  | Drawn switched ground normal, unpatched; 0.1 ohm under D16/T12. |
<!-- end generated mixer parts -->
