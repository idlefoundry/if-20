No independent candidate meets every target and start guard against L3q; D33 requires reporting the gaps and stopping for the lead.
All thirty planned case/rung combinations are recorded on unchanged D32 cards: seventeen complete 300 ms and thirteen collapse.
Twenty-three transients are new; seven identical D32 decks and native plots are reused without mixing machines or revisions.
All run on omarchy with ngspice 47, nice 19, ionice class 3, the kit's slots and timing lock, and a 1200 CPU s bound.
No CPU limit is reached; the new runs cost 3405.904460 analysis CPU s, and retained runs cost 1899.169880 CPU s.
No part, card, trim, rail, protected record, other branch or remote is changed.

L3h and L3q use reltol 1e-4 and trtol 1, with maximum steps of 1 and 0.5 us.
L3q completes and passes all starts: costs are 395.587, 683.197 and 304.032 CPU s for plain, bright and driven.
Their rejected fractions are 9.984, 13.419 and 9.097 percent, using rejected / (accepted + rejected).
C6 at 20 ms is 4.193254589328 V for plain and driven, and 4.193254360732 V for bright.
Every completed start guard passes except L0 bright, whose VCO2 cycle-to-cycle change is 0.130783 percent against 0.1 percent.
The output detector measures the strongest continuously interpolated spectral line independently of VCO1, and reports their ratio.
Its synthetic resonant-wave test recovers 805.271 Hz through harmonics and DC drift with a 551.731 Hz drive within 5 ppm.
L3q driven measures 807.071096 Hz, or 1.239048214 ms, at 1.462807 times VCO1's frequency.

L0 through L3 miss targets in all three cases; the tables report every period, envelope, harmonic and residual gap against L3q.
L3 plain's VCO errors are 86.806 and 72.172 ppm; attack error is 12.4561 percent, largest harmonic error 2.435166 dB, and residual -20.879 dB.
L3h bright's VCO errors are 42.974 and 38.789 ppm, release error 0.2133 percent, largest harmonic error 0.450943 dB, and residual -73.751 dB.
L3h driven's output-period error is 48.026 ppm, attack error 1.1116 percent, largest harmonic error 15.978183 dB, and residual -33.318 dB.
L3h plain collapses at 297.580 ms at Q5; its minimum saved step is 0.008382 ps, cost 342.371 CPU s, and rejected fraction 13.422 percent.
Every informational L4 through L7 case collapses; each exact time, named element, attempted and saved step, cost and rejection count is retained.
L6 and L7 bright fail at the initial timepoint after the transient operating-point fallback fails, naming j_mg_q17.
Both report zero accepted and ten rejected points, a 100 percent fraction, and no transient rawfile or step size.
The recorder first rejected this log form; its interruption is preserved, a tested exact classifier now records it as a failed rung, and the same transient is not rerun.
The strict note gate still rejects every collapse, and the study classifier rejects additional diagnostics, incomplete markers and NaN.

No candidate meets the all-case preview residual and guards; no preview speed-up or approved constant is claimed.
No three-case half-step proof or trapezoidal check is attempted after the empty eligibility result, as D33 directs.
The self-oscillating filter check remains pending factory 7-4 calibration of VR8 and is not investigated.
docs/circuit/convergence.md and docs/work/convergence-d33-study/README.md hold every cost, fraction, measure and gap.
A final read-only pass validates the exact decks and evidence of all thirty runs, including both zero-point collapses.
All 107 required debug workspace tests pass with ngspice required, including thirteen convergence tests and 31 device tests.
Formatting and workspace Clippy pass; docs/work/convergence-d33-study/checks.md holds commands, named coverage and logs.
