The lab now states STRAY_CAPACITANCE = 1e-12 F and writes one cshunt option into
every note, short voice, patch and section deck. Device cards and their fixtures,
typed parts, factory trims, target tolerances and lead-owned records are unchanged.

All 28 prescribed 300 ms runs are recorded on Windows, lab-windows, through
the pinned native kit's four shared slots and timing lock, with a verified
1,200 user CPU-second bound. Their total child user plus system cost is
4,139.297 CPU s. The Linux workstation's initial load exceeded 24; Windows was checked idle.

No setting qualifies. L0 and L1 complete but fail the VCO start guard. L3 and
L3h collapse in all four cases; L3q completes only single VCO. The L3e baseline
completes only bright; L5 collapses in all four cases. Reference and preview
remain unset, and no half-step proof or extra remedy was attempted.

Bright's L0 period errors are 834.200 and 1,083.773 ppm against the 58 ppm target;
L1 errors are 22.328 and 119.814 ppm. Other baseline comparisons are unavailable
because L3e collapses. Absolute completed measures and every rung's gaps remain
in convergence.md, with both earlier studies preserved as history.

Collapses increased from 11 to 18. Rejected fractions range from 5.003997 to
28.383234 percent, versus 6.399480 to 25.967111 percent before; they fell in
seven of 28 paired records. Study 2 used the Linux workstation, so these historical differences
cannot be attributed solely to capacitance. The common 70.019 ms failures occur
during the new key's edge; the reported element is not an identified root cause.

The four extra paired runs cost 787.859 CPU s, reusing L3 after records where
possible. Default VCO pitch shifts are -1.262310 and -2.044794 cents in the
shared steady prefix. The high-pass mean shifts -1.335518 cents, but its before
trace fails the unchanged steady-period guard. Envelope and low-pass shifts
are unavailable because the capacitance runs collapse before their windows.

Fmt, workspace Clippy with warnings denied, and REQUIRE_NGSPICE=1 debug workspace
tests pass: 149 passed, zero failed, one existing slow calibration
test ignored. Fourteen completed short patch gates supplied refreshed retained
evidence; collection ran no extra simulation. Exact decks, retained logs, accounting,
metadata, checks and offline reproduction helpers are in convergence-3-study.

For the lead, record D45 and A29 on merge. This worker stopped at no choice on w/convergence-3.
For the circuit-plugin skill: a global shunt does not establish convergence;
retain failed runs and unavailable measurements without relaxing their guards.
