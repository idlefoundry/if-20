# Device models report

Completed on omarchy, 2026-10-06, on w/devices.
Typed BJT, diode, JFET, amplifier, comparator, CMOS, null-port and optical parameters
now generate their cards independently of the voice blocks. The blocks were untouched.
The TR-808 and SY-1 precedents are reused and cited in components.md.
Amplifier activation functions are absent; the 4558 bias flows outward.
The Korg35 JFET now gives 5.324 mS at 0.5 mA, with the sheet's 13 pF and 2.6 pF anchors.
The 2SK30A capacitance anchors are checked separately at their distinct biases.
CMOS input protection and correct proxy input loads are represented at 15 V.
The amplifier drive accounts for its specified test load; slew measures 1.000 V/us
for the 4558, 19.981 V/us for TL08x and 9.000 V/us for CA3140.

All 25 named device tests pass in debug with REQUIRE_NGSPICE=1 and ngspice 47.
Workspace tests, cargo fmt --all -- --check and workspace clippy with -D warnings pass.
Builds and tests used a private target, four build jobs, nice 19 and idle I/O priority.
Only plugin-kit-spice ran simulations, using its machine-wide slots and timing lock.
The optional MS20_DEVICES_CACHE keeps netlist-hashed runs tagged with version and machine.
Named measurement guards reject NaN, missing analyses/vectors and short results.
The tests enforce published limits; typical-only targets have stated numerical budgets.
No qualified anchor misses its published limits. Comparator response is 1.388 us
against a 1.3 us typical, within the stated 10 % approximation budget.

The Korg35's 2SC1623 and 2SA812 remain generic with low confidence and assumed BR 4.
The selected VCA's colour rank, diode and LED curves, noise spectrum, photocoupler,
null-port behaviour, protection curves and historical die equivalence remain unqualified.
components.md lists every parameter's provenance, test conditions and omissions.

Wanted: 2SC1623.pdf, the NEC scan listed at
https://www.alldatasheet.com/datasheet-pdf/pdf/5852/NEC/2SC1623.html
(60.97 Kbytes advertised, six pages), to constrain Korg35 Q1 to Q3's gain and charge.
Wanted: 2SA812.pdf, the NEC scan listed at
https://www.alldatasheet.com/datasheet-pdf/pdf/5833/NEC/2SA812.html
(241.88 Kbytes advertised, four pages), to constrain Korg35 Q5's PNP behaviour.
These are search-index size estimates, not measured bytes; hashes remain unknown.
No source files were downloaded. The lead must obtain approval before acquisition.

The implementation commits are 06cf56d and 42bbbc0. This report and components.md
complete the branch's evidence; nothing was pushed or merged.
