The authorised generic BJT experiment lowers both VCO reset peaks below the 2SC1685's 100 mA collector rating.
Only Q2SC1623's RB, RE, RC and IKF change to 200 ohm, 0.3 ohm, 1 ohm and 0.4 A; all five cards of the generic set carry them.
They are GS, borrowed from the cached NEC 2SC945 gain and noise curves and that proxy's generic resistances.
The lead decides retention as proposed D38. No other card field, part, trim, option or start changes.
The exact decks, logs, CPU accounting, counters, individual resets and checks are in docs/work/bjt-ohmic/README.md.

Omarchy's load exceeded 150; Windows was idle. All four experimental runs use Windows ngspice 47 and a 1200 user CPU-second job limit.
The full thirteen-section plain voice uses D28's 20 ms held-key start, the original 10 us ramps and the study's 300 ms duration.
The new before L3q collapses at 134.408 ms, VCO1 Q5, with an attempted step of 6.25e-19 s.
It costs 224.016 child CPU seconds, accepts 514022 points, rejects 59647 or 10.397459 percent, and saves a minimum step of 0.003414 ps.
This Windows result differs from the earlier completed omarchy L3q; only the new Windows reset numbers form the controlled comparison.

VCO1 Q3's saved collector peak falls from 543.474 to 30.165 mA; VCO2 Q10's from 530.038 to 29.997 mA.
Before peaks exceed the 100 mA rating by factors of 5.435 and 5.300, and the sheet's separate 200 mA peak rating by 2.717 and 2.650.
Timing-capacitor discharge, measured from 90 to 10 percent with the timing resistance unchanged at 10 ohm, rises from median 147.387 to 1263.573 ns and 72.511 to 617.033 ns.
The minimum accepted steps within 2 us of complete resets rise from 0.009701 to 17.788993 ps and 0.155626 to 19.754011 ps.
Every complete reset is retained: 74 and 75 before, 160 each after. The common 80 to 120 ms window confirms the current and duration changes.

After L3q and L3h both complete 300 ms through D31's accepted transient operating-point fallback, including exactly its three failed-stage warnings and completion.
They cost 357.031 and 284.469 child CPU seconds, accept 998719 and 716877 points, and reject 10.066474 and 13.936410 percent.
Their global minimum steps are 1.924697 and 1.922959 ps. Hold voltage at 20 ms is 4.193254358 V in both; both start guards pass before key-on at 70.014 ms.
After L4 fails during operating-point recovery, with no accepted transient point: “Timestep too small; initial timepoint: trouble with j2sk30agr-instance j_vco2_q12”.
It costs 0.421875 child CPU seconds; its six rejected startup points provide no transient step trace or hold measurement.
Historically, omarchy's L3h collapsed at 297.580 ms and L4 at 2.42679 ms, both at VCO1 Q5; those comparisons cross machines.
Thus the tested L3q and L3h transient collapses disappear, but L4 remains a failed start. No solver choice or convergence proof is made.

All 31 device tests pass before and after. The rank and Cob targets remain unchanged; 2SC1685 hFE is 365.056 to 370.034 and 2SA564 hFE 372.430 to 377.694.
Their Cob changes from 3.500498941 to 3.500430528 pF. Formatting, Clippy, five Python measurement tests and the exact D31 recovery guard test pass.
Full workspace testing fails in esp_converter_tracks_from_the_hysteresis_boundary_to_the_manual_cv_range at 1150 Hz: the final CV windows differ by 1.363689 mV against a 1 mV settling guard.
The ESP suite has seven passes and one failure; later suites were not reached. Its exact error is retained, and no ESP investigation or remedy follows.
The experimental change and bounded evidence are committed. Lead-owned records, study constants and solver choices remain unchanged; work stops here.
