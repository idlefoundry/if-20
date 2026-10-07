# Conventions of the transcription

The typed parts, builder and section gathering follow `tr808-circuit`; the lab's
element writer and parts table follow `tr808-lab`. Only the power section is
filled at this commit. Requests for an unfinished section return an error.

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
| Amplifier or comparator. | Plus, minus, output, positive supply, negative supply/common. |
| Fixed regulator. | Input, common, output; actual package pins are recorded separately. |
| Other subcircuit. | Explicit node order and pin string supplied by its builder. |

Values are SI quantities with `K`, `MEG`, `U`, `N` and `P` unit constants.
Taper letters are source metadata. Panel and trim positions are electrical
wiper fractions: zero is terminal 1, one is terminal 3. No generic logarithmic
curve is imposed on an A taper. End positions retain 0.1 ohm per segment while
preserving total track resistance. Default trims are uncalibrated midpoints.
The panel shape supplies names for later sections, not a calibrated patch.

`ms20-lab parts power` generates the supply's Markdown parts table. `ms20-lab
power-netlist` writes its standalone bench. Each typed part produces an element
line with its drawing reference; a pot produces two labelled resistor lines.
The generated supply table is checked against the checked-in document and its
netlist by `power_table_and_netlist_match_each_drawn_part`.
