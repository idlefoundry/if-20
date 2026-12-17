On 2026-11-04 on the Linux workstation, the Korg35's 2SC1623 and 2SA812 cards were derived
from the cached NEC sheets, read in zoomed crops and checked against main's hashes.
I propose L5 and M5, respectively: both include NEC's nominal hFE 200; Korg's
selection remains unknown. The component record identifies every derived and GS parameter.
The named sheet tests enforce gain, VBE, saturation, capacitance, bandwidth,
output admittance, high-current gain rolloff and cutoff-current anchors.

The former generic values now live in separate D38 NPN and PNP bases.
The named all_sections_outside_korg35_chips_keep_byte_identical_netlists test
proves every section's elements and every other model definition unchanged.
Only IC9 and IC10 instantiate the three changed models; common libraries also
emit those three definitions unused in other sections.

The 2SK94 has GS 1 ohm contacts at both terminals. Their source feedback changes
terminal charge, so CGS and CGD were rederived to retain the unchanged 13 pF and
2.6 pF tests. VTO, BETA, LAMBDA, PB and gate IS remain unchanged.

The single four-case experiment retained the exact original fixtures, traces,
grids, trims and solver settings; executable comparisons allow only three model lines.
L3e at 1 MHz collapsed at 62.62 ms, naming high-pass Q4, after 245.352 analysis CPU seconds.
L3e at 2 MHz collapsed at 62.85 ms, naming high-pass Q4, after 409.159 analysis CPU seconds.
L3h at 1 MHz collapsed at 250.01 ms, now naming high-pass Q4, after 1445.67 analysis CPU seconds.
L3q at 1 MHz collapsed at 125.03 ms, naming high-pass Q4, after 360.341 analysis CPU seconds.
No cause is identified. No ladder, half-step proof, output study or VCA cut followed.
Neither a filter setting nor its audio grid is qualified.

All 33 device tests, the netlist regression and the study unit tests pass.
Fmt and clippy with warnings denied pass in debug. Required workspace tests
fail three manual-patch checks: two hit that runner's load precheck, and one
rejects retained deck hashes from the old cards. No new manual-patch run started.
Regenerating fourteen patch gates would exceed this task after its four-case stop.
The chain-smoke load precheck was separately resolved by an explicit shared-slot
option, preserving all locks, priorities, CPU bounds and numerical settings.

Commit f514cb8 derives the cards; cb61f0f adds the bounded study phase;
919ba9f lets required chain checks explicitly share the busy machine's slots.
The evidence directory holds the derivation, commands, full logs, CPU and wall
times, original and revised deck hashes, raw hashes and the stopped outcome.
The PDFs and dense run cache remain private. No other card, part or trim changed;
nothing was pushed or merged, and the lead's records and assumptions were untouched.
