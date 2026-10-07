The D28 whole-voice gate fails, and the worker has stopped as requested.
Local main at a986dfe was merged in e2ca49a; 1646b76 implements the held previous note.
Key 24 stays held from 0 to 20 ms and releases over the same 10 us ramp.
Both envelopes and both VCOs are assessed only after 20.010 ms, before the next press.
The five-millisecond test now requests 25.010 ms and retains failed runs for diagnosis.

On omarchy, ngspice 47 stops at 22.309937626152 us while the key is still held.
It reports Timestep too small at j2sk30agr-instance j_sh_f1, the sample-and-hold JFET.
The attempted step is 2.5e-18 s; the smallest saved step is 0.206179444042 ps.
Under a 120 CPU s limit, it reports 0.637594 analysis CPU s and 111 accepted points.
Dynamic gmin stepping completed; the initial and last saved C6 voltages are 4.193254589348 V.
The saved hold gate also remains near 4.193109290541 V.
This trace does not show the earlier near-zero hold state or keyboard release collapse.
It does not identify the root cause of the named F1 failure.

C6 at 20 ms, post-release settling times, note pitch and complete-note cost are unavailable.
The saved transient ends before the requested voltage measurement and release.
No startup prefix, full note, three-case ladder, half-step proof or preview was started.
No reference or preview choice is proved; provisional options remain unchanged.

docs/work/convergence-d28/README.md records the bounded evidence and its limits.
Its gate directory retains the exact deck, log, settings and native-point diagnostics.
Rawfiles and CPU wrappers remain locally and are ignored; each run uses the kit's slots and timing lock.
docs/circuit/convergence.md records this failure and retains the earlier experiments.
docs/circuit/timing.md labels the previous twelve-section measurements as historical.
Formatting and Clippy pass; required debug workspace tests have 82 passes and the same F1 gate failure.
No part, card, trim, solver option, protected record, remote or machine setting was changed by the worker.
