The lead clarifies that numerical measure and start-guard misses are rung results, not study stops.
The lab separates completed transients, start guards, measurements and CPU-limit outcomes and continues the stated ladder.
Resume checks the exact deck, analysis, machine, simulator and options, preserving original settings and recording new evaluation files.
Two L0 traces were reused, and seven new bounded study transients ran on omarchy with ngspice 47.
Every study run uses nice 19, ionice class 3, the kit's shared slots and timing lock, and a 1200 CPU s limit.
No CPU limit was reached; no part, card, trim, rail, protected record, other branch or remote changed.
The driven case keeps VCO1 sawtooth at level 10, VCO2 at 0, low-pass cutoff 5 and peak 10, and the high-pass open.
The self-oscillation check remains pending factory 7-4 calibration of VR8; its circuit question was not investigated.

L0 uses Gear order 2, reltol 1e-3, trtol 7 and a 4 us maximum step; all three transients complete.
Plain and driven pass their start guards; bright's 0.108633 percent adjacent-period jitter disqualifies the rung and the walk continues.
Their reported analysis costs are 83.572300, 185.138000 and 86.446400 CPU s for plain, bright and driven.
L1 keeps reltol 1e-3 and trtol 7 with a 2 us maximum step; all three guards pass and all measures resolve.
Its plain, bright and driven costs are 98.057200, 195.622000 and 96.895100 CPU s.
L2 uses reltol 1e-4, trtol 7 and a 2 us maximum step; plain and bright complete and pass their guards at 202.572000 and 311.690000 CPU s.

L2 driven low-pass suffers an actual timestep collapse, a stop condition under the clarified rule.
Its exact diagnostic is: doAnalyses: TRAN:  Timestep too small; time = 0.231022, timestep = 2.5e-18: trouble with j2sk30agr-instance j_keyboard_j23
Dynamic gmin stepping completes; the transient aborts despite a zero process exit status and normal final batch marker.
The log gate rejects the error, and the finite-data gate rejects the short coverage.
The last saved time is 231.021561296756 ms; the run reports 144.563 CPU s, 302861 accepted and 56474 rejected points.
Child CPU accounting records 144.389 s; its minimum saved step is 0.098365760 ps, distinct from the attempted step in the error.
The retained partial trace confirms C6 at 20 ms is 4.193254589345 V and all pre-key start guards pass.
VCO1 and VCO2 are steady at 39.754675 and 39.782329 ms; EG1 and EG2 confirm released at 62.727103 and 50.409734 ms.
The collapse is about 41 ms after the new key finishes releasing; its cause is not established.
No further rung, remedy, changed start, part, card or trim was tried.

L1 is the tightest completed common rung, not an approved reference; its self-comparison passes by construction.
Every completed run's periods, envelope times, ten harmonics and aligned residual against L1 are tabulated; the short run is excluded.
The L2 plain and bright measurements differ materially from L1, without establishing why.
L3 through L7, half-step proof and trapezoidal cross-check were not run after the simulator failure.
No reference or preview setting, speed-up or approved constant is claimed; note defaults remain provisional.
The note renderer can carry explicit solver options and their recorded step through export and retained-note reanalysis.
docs/circuit/convergence.md and docs/work/convergence-driven-study/README.md retain all costs, measures, native evidence, exact decks and logs.
All 96 required debug workspace tests pass with ngspice required; formatting and workspace Clippy pass.
Eight convergence tests enforce every target, valid and finite input, known measurements, guard-miss disqualification and strict CPU-limit classification.
