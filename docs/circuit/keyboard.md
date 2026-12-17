# Keyboard pitch, trigger, hold and portamento

The source is service PDF page 4, KLM-127 OLD PRODUCTION, rendered at 300 dpi.
Coordinates below give width x height +x +y on the primary scan. The independent
review is `review/transcription-r1-pitch.md`; the builders it checked are at
`2c66ae6`. Device cards are the typed D15 models, with their limits in
`components.md`. Positions are electrical fractions under A5; defaults are
uncalibrated. Open output jacks add no element; their tip and sleeve nodes are
identified below. The generated table lists the electrically used terminals.

The 37 contacts connect the selected tap to +15 V. The divider produces a
voltage proportional to frequency. IC4.a buffers the scaled bus; R30 and VR10
feed Q23's channel and C6. IC5 buffers the stored voltage to R46, J33's tip
(`keyboard_cv`) and J26's switched normal. R207 pulls J26's tip (`vco1_cv`)
towards +15 V. J33's sleeve is ground. J24, in VCO2, receives J26's normal.

IC13.a detects the key voltage against R88/R87's reference. IC13.b's delayed,
regenerative transition drives D11, the attenuated J32 trigger tip
(`keyboard_trigger`, sleeve ground), LED2 and R80's envelope-trigger normal
(`keyboard_normal_trigger`). The edge detector Q16, the two PNP transistors
Q14/Q15 and the three diodes to Q13's base reopen the storage channel when a
new key voltage arrives and hold it after release. R31 branches before VR10;
portamento does not move the hold-gate feed to the far side of its track.

The divider's undrawn middle remains the eighteen-shunt hypothesis D14/A14.
The visible ends show 403 ohm and 427 ohm intertaps, two 61.9k shunts, a 6.8k
low-end return and a separate 403 ohm terminal. The bare terminal is not drawn
as an oval metal-film part. `Inventory17Missing { odd_node }` exposes each
interior omission separately; no candidate is certified by pitch fitting.
`KEY24` is the selected ideal contact in the default table, not a printed
reference. `parts_for_keys` retains the 37 possible taps and allows multiple
contacts; unselected contacts are open. A3's contact is controlled by the
`key_pressed` bench input, with a 10 us edge, rather than a software priority.

Readings are in crops 1000 x 700 +330 +940 (divider and IC4),
1000 x 720 +300 +1300 (trigger and hold) and 750 x 620 +1020 +940
(portamento, Q23, IC5, J26 and J33). Q23's channel ends are unlettered; the
chosen drain/source assignment is retained visibly, review U7. Keyboard PNPs
are printed A564A S; the list names 2SA564 S. D15 does not distinguish the A
suffix. The diode above R134 has no printed designator and is named
`D_HOLD_UNNUMBERED`. Its anode comes through R86 and cathode goes to Q13's
base. There is no new value erratum here.

The typed table has 112 parts: 56 divider resistors, one selected contact,
30 other fixed resistors, seven capacitors, three variable tracks, four BJT
packages, one JFET, four ordinary diodes, LED2, four amplifier instances and
J26's normal. The amplifier instances occupy IC4.a, IC5 and IC13.a/b; IC4.b
is shared with total modulation and counted there electrically, not as a new
package. The class test checks R34 2.94k and R35 4.27k against one listed
metal-film part each, and C6 0.22 uF against the one polypropylene entry.
The expansion has nineteen total 403 ohm resistors, eighteen oval intertaps
and one bare terminal; the list's eighteen metal-film 403 ohm parts do not
establish the terminal's class. The eighteen 427 ohm intertaps plus the four
VCO reset resistors account for the listed twenty-two 427 ohm parts. Eighteen
61.9k shunts still exceed the listed seventeen by one, as D14 declares.
C18 contributes one of the six listed 1 uF electrolytics. VR3 and VR4
contribute one 10KB and one 100KB semi-fixed track; VR10 one of six 2MA
rotary tracks. Carbon resistors and Mylar capacitors are not listed (D12).
The parts list's crops are on PDF page 11 at 300 dpi: 750 x 800 +250 +640
(resistors), 750 x 800 +990 +440 (selected capacitors and transistors),
750 x 800 +1720 +430 (controls), and 750 x 800 +990 +1800 (ICs and trims).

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

<!-- generated keyboard parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| KEY_LOW_SHUNT | 6.8 kohm | keyboard_key0, 0 |  | Unnumbered 6.8k at the first contact, as drawn. |
| KEY_SERIES00 | 403 ohm | keyboard_key0, keyboard_key1 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES01 | 427 ohm | keyboard_key1, keyboard_key2 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES02 | 403 ohm | keyboard_key2, keyboard_key3 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES03 | 427 ohm | keyboard_key3, keyboard_key4 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES04 | 403 ohm | keyboard_key4, keyboard_key5 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES05 | 427 ohm | keyboard_key5, keyboard_key6 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES06 | 403 ohm | keyboard_key6, keyboard_key7 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES07 | 427 ohm | keyboard_key7, keyboard_key8 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES08 | 403 ohm | keyboard_key8, keyboard_key9 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES09 | 427 ohm | keyboard_key9, keyboard_key10 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES10 | 403 ohm | keyboard_key10, keyboard_key11 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES11 | 427 ohm | keyboard_key11, keyboard_key12 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES12 | 403 ohm | keyboard_key12, keyboard_key13 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES13 | 427 ohm | keyboard_key13, keyboard_key14 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES14 | 403 ohm | keyboard_key14, keyboard_key15 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES15 | 427 ohm | keyboard_key15, keyboard_key16 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES16 | 403 ohm | keyboard_key16, keyboard_key17 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES17 | 427 ohm | keyboard_key17, keyboard_key18 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES18 | 403 ohm | keyboard_key18, keyboard_key19 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES19 | 427 ohm | keyboard_key19, keyboard_key20 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES20 | 403 ohm | keyboard_key20, keyboard_key21 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES21 | 427 ohm | keyboard_key21, keyboard_key22 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES22 | 403 ohm | keyboard_key22, keyboard_key23 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES23 | 427 ohm | keyboard_key23, keyboard_key24 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES24 | 403 ohm | keyboard_key24, keyboard_key25 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES25 | 427 ohm | keyboard_key25, keyboard_key26 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES26 | 403 ohm | keyboard_key26, keyboard_key27 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES27 | 427 ohm | keyboard_key27, keyboard_key28 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES28 | 403 ohm | keyboard_key28, keyboard_key29 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES29 | 427 ohm | keyboard_key29, keyboard_key30 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES30 | 403 ohm | keyboard_key30, keyboard_key31 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES31 | 427 ohm | keyboard_key31, keyboard_key32 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES32 | 403 ohm | keyboard_key32, keyboard_key33 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES33 | 427 ohm | keyboard_key33, keyboard_key34 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES34 | 403 ohm | keyboard_key34, keyboard_key35 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SERIES35 | 427 ohm | keyboard_key35, keyboard_key36 |  | Unnumbered intertap; undrawn middle expanded under D14, not authenticated. |
| KEY_SHUNT01 | 61.9 kohm | keyboard_key1, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT03 | 61.9 kohm | keyboard_key3, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT05 | 61.9 kohm | keyboard_key5, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT07 | 61.9 kohm | keyboard_key7, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT09 | 61.9 kohm | keyboard_key9, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT11 | 61.9 kohm | keyboard_key11, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT13 | 61.9 kohm | keyboard_key13, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT15 | 61.9 kohm | keyboard_key15, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT17 | 61.9 kohm | keyboard_key17, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT19 | 61.9 kohm | keyboard_key19, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT21 | 61.9 kohm | keyboard_key21, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT23 | 61.9 kohm | keyboard_key23, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT25 | 61.9 kohm | keyboard_key25, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT27 | 61.9 kohm | keyboard_key27, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT29 | 61.9 kohm | keyboard_key29, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT31 | 61.9 kohm | keyboard_key31, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT33 | 61.9 kohm | keyboard_key33, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_SHUNT35 | 61.9 kohm | keyboard_key35, 0 |  | Unnumbered 61.9k shunt; eighteen-shunt D14 hypothesis. List gives seventeen. |
| KEY_TERMINAL | 403 ohm | keyboard_key36, keyboard_keyboard_bus |  | Unnumbered terminal resistor; bare zigzag, unlike oval metal-film intertaps. |
| KEY24 | Ideal key contact; 0.1 ohm closed | vp, keyboard_key24, key_pressed, 0 |  | Unnumbered ideal contact, A3. Unselected contacts are open; 0.1 ohm under D16. |
| R34 | 2.94 kohm | keyboard_keyboard_bus, keyboard_key_plus |  |  |
| R35 | 4.27 kohm | keyboard_key_plus, 0 |  |  |
| VR4 | 1e5 ohm B; rheostat fraction 0.5 | keyboard_keyboard_bus, keyboard_key_ratio_low |  | 100KB ratio trim; only the two used track terminals are drawn. |
| R33 | 68 kohm | keyboard_key_ratio_low, 0 |  |  |
| IC4.a | OA4558 | keyboard_key_plus, keyboard_key_buffer, keyboard_key_buffer, vp, vn | 3,2,1,8,4 |  |
| R30 | 680 ohm | keyboard_key_buffer, keyboard_portamento_feed |  |  |
| VR10 | 2e6 ohm A; rheostat fraction 0 | keyboard_portamento_feed, keyboard_key_channel |  | 2MA portamento, electrical resistance fraction; no taper law inferred. |
| R31 | 10 Mohm | keyboard_portamento_feed, keyboard_key_hold_gate |  |  |
| C7 | 100 pF | keyboard_key_hold_gate, 0 |  |  |
| J23 | J2SK30AGR | keyboard_key_channel, keyboard_key_hold_gate, keyboard_key_storage | 3,2,1 | 2SK30A GR; unlettered channel ends assigned D=key_channel, S=key_storage (review U7). |
| IC5 | CA3140_NULL | keyboard_key_storage, keyboard_key_buffered, keyboard_key_buffered, vp, vn, keyboard_key_null1, keyboard_key_null5 | 3,2,6,7,4,1,5 |  |
| C6 | 220 nF | keyboard_key_storage, 0 |  |  |
| VR3 | 1e4 ohm; fraction 0.5 | keyboard_key_null1, keyboard_key_null_wiper, keyboard_key_null5 |  |  |
| R32 | 1 kohm | keyboard_key_null_wiper, vn |  |  |
| R46 | 100 ohm | keyboard_key_buffered, keyboard_cv |  |  |
| R141 | 100 kohm | keyboard_keyboard_bus, keyboard_key_detect_minus |  |  |
| R88 | 33 kohm | vp, keyboard_key_detect_plus |  |  |
| R87 | 1 kohm | keyboard_key_detect_plus, 0 |  |  |
| IC13.a | OA4558 | keyboard_key_detect_plus, keyboard_key_detect_minus, keyboard_key_detect, vp, vn | 3,2,1,8,4 |  |
| R85 | 1 Mohm | keyboard_key_detect, keyboard_key_trigger_delay |  |  |
| C17 | 10 nF | keyboard_key_trigger_delay, 0 |  |  |
| R84 | 1 Mohm | keyboard_key_trigger_delay, keyboard_key_trigger_plus |  |  |
| R83 | 10 Mohm | keyboard_key_trigger_drive, keyboard_key_trigger_plus |  |  |
| IC13.b | OA4558 | keyboard_key_trigger_plus, 0, keyboard_key_trigger_drive, vp, vn | 5,6,7,8,4 |  |
| D11 | D1S1555 | keyboard_key_trigger_drive, keyboard_key_trigger_diode |  |  |
| R82 | 4.3 kohm | keyboard_key_trigger_diode, keyboard_trigger |  |  |
| R81 | 2.7 kohm | keyboard_trigger, 0 |  |  |
| R80 | 100 kohm | keyboard_key_trigger_drive, keyboard_normal_trigger |  |  |
| LED2 | DLED | vp, keyboard_key_led_cathode |  |  |
| R89 | 4.7 kohm | keyboard_key_led_cathode, keyboard_key_trigger_drive |  |  |
| C21 | 1 nF | keyboard_keyboard_bus, keyboard_key_edge_feed |  |  |
| R142 | 68 kohm | keyboard_key_edge_feed, keyboard_key_edge_base |  |  |
| Q16 | Q2SC1685S | keyboard_key_edge_collector, keyboard_key_edge_base, 0 | 2,3,1 |  |
| R140 | 6.8 kohm | vp, keyboard_key_edge_collector |  |  |
| R143 | 3.3 Mohm | keyboard_key_edge_collector, keyboard_key_edge_base |  |  |
| C20 | 22 pF | keyboard_key_edge_collector, keyboard_key_edge_base |  |  |
| C19 | 22 nF | keyboard_key_edge_collector, keyboard_key_p15_base |  |  |
| R139 | 100 kohm | keyboard_key_p15_base, 0 |  |  |
| R137 | 100 kohm | vp, keyboard_key_p15_emitter |  |  |
| R135 | 100 kohm | vp, keyboard_key_p14_emitter |  |  |
| C18 | 1 uF | keyboard_key_p15_emitter, keyboard_key_p14_emitter |  | 1 uF, 50 V; plus on Q15 emitter, as drawn. |
| Q15 | Q2SA564S | keyboard_key_p15_collector, keyboard_key_p15_base, keyboard_key_p15_emitter | 2,3,1 | Drawing A564A S; inventory 2SA564 S. A suffix remains unresolved; D15 family proxy. |
| Q14 | Q2SA564S | keyboard_key_p14_collector, 0, keyboard_key_p14_emitter | 2,3,1 | Drawing A564A S; inventory 2SA564 S. A suffix remains unresolved; D15 family proxy. |
| R138 | 47 kohm | keyboard_key_p15_collector, vn |  |  |
| R136 | 47 kohm | keyboard_key_p14_collector, vn |  |  |
| D13 | D1S1555 | keyboard_key_p15_collector, keyboard_key_hold_base |  |  |
| D12 | D1S1555 | keyboard_key_p14_collector, keyboard_key_hold_base |  |  |
| D_HOLD_UNNUMBERED | D1S1555 | keyboard_key_detect_diode, keyboard_key_hold_base |  | Unnumbered diode above R134, default 1S-1555, identified by its terminals. |
| Q13 | Q2SC1685S | keyboard_key_hold_gate, keyboard_key_hold_base, keyboard_key_hold_emitter | 2,3,1 |  |
| R86 | 47 kohm | keyboard_key_detect, keyboard_key_detect_diode |  |  |
| R133 | 100 kohm | keyboard_key_hold_emitter, keyboard_key_hold_base |  |  |
| R134 | 4.7 kohm | keyboard_key_hold_emitter, 0 |  |  |
| R132 | 6.8 kohm | keyboard_key_hold_emitter, vn |  |  |
| J26.normal | 0.1 ohm | keyboard_cv, vco1_cv |  | Drawn switched normal, unpatched; 0.1 ohm under D16/T12. |
| R207 | 22 Mohm | vp, vco1_cv |  |  |
<!-- end generated keyboard parts -->
