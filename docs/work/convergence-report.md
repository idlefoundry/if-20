The authorised KLM-128 isolation sweep is finished, and the worker has stopped.
It does not identify one auxiliary section as the cause of the original 21.914 us J23 failure.
Commit 63d0cde adds the bounded diagnostic command and its three passing tests.
The device models, typed parts, solver options and production voice remain as in 6013890.

Twelve runs requested 50 us on omarchy under a 30 CPU s limit through the kit.
The twelve-section control passes. Each of the four single additions reaches 50 us with rejected startup warnings.
Their fallback states leave the hold capacitor near zero, rather than D23's 4.193 V previous note.
The wheel/noise and wheel/sample-and-hold pairs pass; noise/sample-and-hold and noise/modulation-VCA reach 50 us with warnings.
Wheel/modulation-VCA stops at 15.006981 us at VCO1 Q5, with a smallest saved step of 22.114 fs.
Sample-and-hold/modulation-VCA stops at 19.087413 us at sample-and-hold F1, with a 30.132 fs smallest step.
The whole 50 us voice stops at 15.476262 us at F1, with a 9.150 fs smallest step.
None of the twelve runs reproduces the keyboard J23 collapse. Total analysis cost is 7.185988 CPU s.

Wheel, noise and sample-and-hold share only ideal rails and ground with the twelve-section voice.
Modulation VCA additionally loads EG1's eg1_mvca distribution branch through R22 10k; J15 has no normal contact.
Noise is unselected, and sample-and-hold and wheel have no patch or normal into a voice signal.
Noise knots at 10.416667, 15.625000, 20.833333 and 26.041667 us add shared solver breakpoints.
There is no noise knot at 21.914 us, and the whole short run stops before the 15.625 us knot.
The ideal key contact opens near 15 us, at the middle of its 10 to 20 us control ramp.
Its bus edge drives the keyboard's C21/Q16 and Q15/Q14/Q13 hold-gate network independently of auxiliary patching.
The shared solve, operating-point selection and adaptive time grid are implicated; a unique electrical cause is not proved.

docs/work/convergence-isolation/README.md holds the complete cost, step and fastest-node tables and coupling analysis.
Every run retains its deck, log, settings and native-point keyboard CSV; rawfiles remain locally and are ignored.
The sparse-window analysis was widened once and reanalysed from saved data, without rerunning any transient.
Formatting and Clippy pass. Required debug workspace tests have 80 passes and the original 5 ms J23 failure.
The power-domain errors are gone; the complete test log is retained with the isolation evidence.
No further experiment, part, card, option, protected record, other branch, remote or machine setting was changed.
