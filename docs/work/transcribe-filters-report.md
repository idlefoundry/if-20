# Report: the filters, VCA, envelopes and modulation generator

Completed on the Linux workstation on 2026-10-07, on branch `w/transcribe-filters`.
The six sections contain 214 typed records: HighPass 47, LowPass 41, VcaOutput 17, EG1 32, EG2 56 and ModulationGenerator 21.
Each Korg35 has its eight-pin package record and eleven internal parts retaining Mori's designators in a separate chip namespace.
The single R110/C25 rail, R108/R109 load, all EG1 distribution branches, package pins and electrical panel fractions are retained.
`ms20-lab parts hp`, `lp`, `vca`, `eg1`, `eg2` and `mg` generated the six checked-in tables and their source pages.

The literal equivalence test consumes 232 reviewed elements and maps both pot halves to one typed track; the two T4 loads have explicit addition rows.
T4 adds KLM-128 R42 and R47; T7 removes J22's invented normal; T10 corrects C43; T12 names the active parts, trimmers and LED and removes the helper wires, phones alias and emitter anchors; T13 records IC23 input pin 3.
The C25 and C35 terminal orders now state their drawn polarity. Contact and pot endpoints retain D16's 0.1 ohm convention, and device substitutions are named D15.
Mutation checks reject changed values, nodes, models, missing parts and extra parts; table and inventory tests check all emitted parts and the covered source classes.
The shared shape test now expects HighPass to be implemented, while retaining its invalid-data checks. Internal chip nodes follow the lowercase convention.

Every section converged alone for 5 ms, and all twelve joined voice sections converged at default tolerances, Gear order 2 and a maximum 2 us step.
The first fresh joined run accepted 2,603 points in 0.733 s wall time on the Linux workstation. The final deck also passed after the node-name correction.
The envelopes receive finite-edge S-triggers; the MG receives a small current kick after the operating point, never an amplifier-output `.ic`.
Both Korg35 anchors proved unnecessary. The joined bench uses the real normals and no external SIGNAL OUT load, with the absent noise boundary held at zero.
All 52 debug workspace tests passed with `REQUIRE_NGSPICE=1`; `cargo fmt --all -- --check` and workspace clippy with `-D warnings` passed.
Run files are in this worktree's `target/filter-runs`, `target/pitch-runs`, `target/power-runs` and `target/device-runs`; they were made on the Linux workstation. `MS20_FILTERS_CACHE` selects the filter cache.

No new reading overturns the review. Primary C43 is clear in page 4 at 300 dpi, 330 x 230 +680 +2900; the alternative glyph is blurred in page 4, 1000 x 700 +900 +5470.
R169 stays 43K, with the named unapproved 4.3k alternative; R127 stays the most likely 2.2K reading; R148 stays the printed 48 ohm. Their crop evidence is in the pages.
The 5 ms checks establish convergence, not calibration, full envelope timing, filter ranges or a reference note.

Proposed A19: The unlabelled volume track is 10kA, inferred from the single Printed 10KA inventory entry. Revisit with original-unit or board evidence.
Proposed A20: Q19 defaults to the reviewed Green/Blue R124 branch; its reused card is not a fit to that colour rank. Revisit at calibration or with selected-device measurements.
Proposed A21: MG Q17/Q18 use inferred 2SK30A O rank and drain/source assignments. Revisit with board evidence and the original unit's rate and shape ranges.
Proposed A22: R42/R47 terminate at ideal virtual ground under D17, excluding IC5's finite input impedance. Revisit when main-output impedance or loading is checked.
Proposed A23: IC23 supply pins 14/7 are +15 V and ground, inferred from its package and the surrounding positive-only logic. Revisit with board evidence.
Proposed A24: The short MG bench uses a 1 uA kick into the integrator after 1.02 ms, with 10 us edges and a 10 us plateau. Replace this with qualified settling and note history before a reference.

Commit `9b08f36` introduces the typed sections, equivalence mapping and convergence benches.
Commit `de28755` supplies the generated pages, inventory and parts tests, lowercase chip names and updated shared shape check.
This report is the final commit; nothing is pushed or merged. The lead's decisions, status and assumptions files are untouched.
