# Conventions of the transcription

The typed parts, builder and section gathering follow `tr808-circuit`; the lab's
element writer and parts table follow `tr808-lab`. Power, the six pitch sections
and the six filter, output, envelope and modulation-generator sections are
filled. Requests for an unfinished section return an error.

The selected source is `Korg_MS-20_Service_Manual.pdf`, identified by its SHA-256
in `sources/manifest.tsv`. PDF page numbers count from one, including the cover;
the printed page is one lower. The main drawing is PDF page 4, printed page 3,
KLM-127 OLD PRODUCTION. KLM-128 and KLM-129 are PDF page 6, printed page 5.
Korg35 internals come from Mori's drawing, `KORG35.pdf` page 3. Board identity
qualifies every reference; no later-production values are mixed in.

Render service pages at 150 dpi with Poppler, retaining their orientation. A crop
is cited as `PDF page 4, 150 dpi, 800 x 350 +80 +200`: width, height, then its
upper-left x and y coordinates in the rendered image. Read values in crops at
most about 1000 x 800 pixels. Locators establish position only. Derived source
images stay in the private cache or temporary directories, outside git.

Node names use lower case. A local name gains its section's prefix, for example
`raw_negative` becomes `power_raw_negative`. A leading `@` marks a global name
and is removed in the netlist. `0` is common ground. No subcircuit port is named
`gnd`. Shared nets beyond the following rails must be documented when added.

| Written name | Netlist name | Meaning |
|---|---|---|
| `@vp` | `vp` | The regulated +15 V rail, ideal in the voice under D4. |
| `@vn` | `vn` | The regulated -15 V rail, ideal in the voice under D4. |
| `@raw` | `raw` | The rectified node labelled +18 V, ideal in the voice under D11. |
| `0` | `0` | The centre tap and common ground. |

The pitch sections share the following additional nets. Output jacks' sleeves
are ground. Only an electrically closed normal or selected contact becomes a
link; output jacks add no load. The waveform selector contacts belong to Mixer,
while the comparator and shapers remain in their oscillator sections.

| Net | Meaning |
|---|---|
| `key_pressed` | Ideal key-contact bench control; not an instrument voltage output. |
| `keyboard_cv` | R46 output, J33 tip and J26 normal source. |
| `keyboard_trigger` | D11/R82/R81 attenuated trigger, J32 tip. |
| `keyboard_normal_trigger` | R80 output, envelope-trigger normal source. |
| `vco1_cv`, `vco2_cv` | J26 and J24 tips, with the drawn unpatched normal chain. |
| `total_modulation`, `external_pitch` | J4 and J6 tips. |
| `mg_triangle`, `eg1_vco` | The absent MG and EG1 distribution normal sources at these benches. |
| `to_vcf`, `exp_control` | Total-modulation follower and the shared exponential bus. |
| `pulse_drive`, `vco2_comparator` | Full comparator outputs to the ring input diodes. |
| `vco1_pulse`, `vco1_saw_wave`, `vco1_triangle` | VCO1 waveform-selector branch nodes. |
| `vco2_saw` | One drawn wire at C12, IC6.a and SW-4; replaces saw/saw2 helper aliases. |
| `vco2_vco2_pulse`, `vco2_vco2_reference` | VCO2's local attenuated pulse and comparator reference, reached by SW-4. |
| `ring_wave`, `white` | Ring output and noise boundary at the selectors. |
| `wave1`, `wave2`, `ext_signal`, `mixed` | Selector commons, J13 tip and IC8.a output. |

`Part` records its board, section, drawing reference, chip instance, kind,
terminal nodes, package pins and reading notes. Korg35 internal builders use
`Parts::in_chip(section, instance)` so that two chips can both retain Mori's
R1 and Q1 without sharing local nodes or element names. The supply retains
KLM-127 references. Multiple amplifier halves later retain explicit package pins.

| Kind | Terminal order |
|---|---|
| Boundary part, excluded electrically. | All drawn connection nodes, with a reason for exclusion; retained as a netlist comment. |
| Resistor, non-polar capacitor, link. | a, b. |
| Polarised capacitor. | Positive, negative, as drawn. |
| Diode. | Anode, cathode. |
| Bipolar transistor. | Collector, base, emitter. |
| JFET. | Drain, gate, source. |
| Pot or trimmer. | Terminal 3, wiper, terminal 1. |
| Rheostat. | The two electrically used track terminals; no undrawn terminal is invented. |
| Ideal key contact. | Contact a, contact b, control positive, control negative. |
| Amplifier or comparator. | Plus, minus, output, positive supply, negative supply/common. |
| Fixed regulator. | Input, common, output; actual package pins are recorded separately. |
| Other subcircuit. | Explicit node order and pin string supplied by its builder. |

Values are SI quantities with `K`, `MEG`, `U`, `N` and `P` unit constants.
Taper letters are source metadata. Panel and trim positions are electrical
wiper fractions: zero is terminal 1, one is terminal 3. No generic logarithmic
curve is imposed on an A taper. End positions retain 0.1 ohm per segment while
preserving total track resistance. Default trims are uncalibrated midpoints.
The panel shape supplies names for later sections, not a calibrated patch.

The filter-side sections add the following shared nets. The high-pass section
owns the one R110/C25 pair and R108/R109 load; the isolated low-pass bench adds
that rail pair once. Korg35 package records are boundaries with eight numbered
terminals, followed by the internal typed parts in their chip namespaces. The
parts table qualifies an internal reference as `IC9.R1` or `IC10.R1`. The
emitted element and local nodes retain that same instance identity.

| Net | Meaning |
|---|---|
| `filter_negative` | R110/C25 shared filtered negative rail, feeding R105, R115 and IC9/IC10 pin 6 only. |
| `hp_out`, `lp_input`, `lp_out` | C14 output, R108/R109 junction at IC10 pin 3, and C32 output at the VCA input. |
| `hp_eg`, `lp_eg` | J14 and J21 tips, normally fed by the sustain-cancelled EG2 TO VCF output. |
| `hp_fc`, `hp_p2`, `hp_p4`, `hp_p5`, `hp_buffer` | IC9's external terminals shared with its internal typed parts. |
| `lp_fc`, `lp_p2`, `lp_p4`, `lp_p5`, `lp_buffer` | IC10's external terminals shared with its internal typed parts. |
| `initial` | J22 tip at D22's anode; no normal under D18/T7. |
| `signal_output` | Volume wiper, J35 SIGNAL OUT and TO PHONES; R42/R47 load it under D17. |
| `eg1_trigger`, `eg2_trigger` | J20 and J27 tips, with the drawn J27-to-J20 and keyboard-to-J27 normal chain. |
| `eg1_reverse`, `eg1_negative` | J11 reverse output and the separate negative internal EG1 output. |
| `eg1_j12`, `eg1_mvca` | Two distinct KLM-128 distribution branches, separate from `eg1_vco`. |
| `eg2_vca`, `eg2_vcf`, `eg2_reverse` | Raw storage follower, sustain-cancelled TO VCF, and J23 reverse output. |
| `mg_pulse` | J7 pulse output; the J3 triangle output remains `mg_triangle`. |

`ms20-lab parts hp`, `lp`, `vca`, `eg1`, `eg2` and `mg` generate the six
filter-side tables. Their pages name the table, equivalence, inventory and
5 ms convergence tests. Each standalone bench and the twelve joined voice
sections use the same typed parts. The joined bench substitutes zero at the
absent noise boundary, replaces the pitch bench's absent MG/EG1 sources by
their actual parts, and adds no external SIGNAL OUT load. Its short operating
point and current kicks are test conditions, not a calibrated reference note.

`ms20-lab parts power` generates the supply's Markdown parts table. `ms20-lab
power-netlist` writes its standalone bench. Each typed part produces an element
line with its drawing reference; a pot produces two labelled resistor lines.
The generated supply table is checked against the checked-in document and its
netlist by `power_table_and_netlist_match_each_drawn_part`.

`ms20-lab parts keyboard`, `vco1`, `vco2`, `ring`, `mixer` and `total`
generate the six pitch tables. The pitch pages name their table, equivalence,
inventory and 5 ms convergence tests. A two-terminal variable track retains
its printed total, taper label and electrical resistance fraction. The
voltage-controlled contact retains A3's idealisation with 0.1 ohm closed
resistance under D16; its open resistance is 1e15 ohm. A 2.5 V threshold is
only a bench convention for the 0/5 V contact control, not a drawn trigger
threshold. Every assumed timing resistor and unnamed contact is labelled.

The five auxiliary sections are filled. Their additional shared nets are
`white`, `pink`, `sh_input`, `sh_clock`, `sh_output`, `mvca_input`,
`eg1_mvca`, `mvca_output`, `wheel`, `button`, `esp_input`,
`esp_amplifier_out`, `esp_filter_out`, `esp_envelope_out`,
`esp_trigger_out` and `esp_cv_out`. `eg1_mvca` is the permanent J15
control tip; the EG1 distribution resistors remain with EG1. ESP is a
standalone block under D4. KLM-128 C3/C4 are retained once in Noise.

`ms20-lab parts noise`, `sh`, `mvca`, `wheel` and `esp` generate the
five auxiliary tables. `aux_tables_match_code_and_netlist_part_for_part`
checks the pages. `reviewed_auxiliary_and_archive_esp_elements_map_both_ways_with_named_fixes`
maps 188 legacy elements to 172 typed records, with every review fix and
D15 replacement named. Pot halves and model helpers map to their track or
package; removed undrawn contacts/anchors map to the corrected part.
The ESP fixture records the archive source hash and exact block settings;
its bench supplies and loads are excluded from the transcription comparison.
An unspecified panel taper, ESP VR3, uses a Trim record solely for its
electrical position; its note retains the panel role and unknown taper.
