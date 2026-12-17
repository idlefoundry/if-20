# VCO 2's buffer load and the converter in circuit (rt-vco-hi-2, 2026-11-09)

At the ideal current 1.887611784702e-5 A (VCO 2, 2 sections, the keyboard's C-3 through the
converter's DC table), ngspice 47, period from 0.5 to 0.6 s:

| Network | Machine | ngspice period, s | Model's map, s | Model |
|---|---|---|---|---|
| Core with buffer and cascode (`core.cir`) | Windows | 9.5630081e-4 | 9.5630128e-4 (Core) | -0.0008 cent |
| The same with C12, R61 and IC6.a's input bias (`loaded.cir`) | Windows | 9.5632119e-4 | 9.5632161e-4 (Loaded) | -0.0008 cent |
| The whole section with its converter (the test's deck) | lab-linux | 9.5631875e-4 | 9.5632161e-4 (Loaded) | -0.0052 cent |
| The section without its converter (`section-without-converter.cir`) | Linux workstation and Windows | 9.561865e-4 and 9.561862e-4 | | (not a valid reference) |

So the buffer's load lengthens VCO 2's period by 0.036 cent (ngspice and the model agree), and the
converter in circuit shortens it by about 0.004 cent. The second part's decomposition (-0.21 cent
from the load, +0.24 from the converter) came from `section-without-converter.cir`: without its
converter `vco1_cv` and `vco2_cv` are joined only by J24's normal and float, ngspice finds its
matrix singular (gmin and source stepping fail, a transient operating point follows) and its period
is 0.245 cent off.

`linux-pitch-loaded.txt`: `examples/pitch_cached.rs vco2 loaded` against the 11 of 16 VCO 2 whole
sections the test has run (the Linux workstation's cache).
