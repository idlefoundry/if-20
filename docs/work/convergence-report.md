The D29 connected-voice gate fails, and the worker has stopped as requested.
Local main at 5ff3eb1 was merged in 4e357b6; be789cb implements D29's section selection.
The plain deck contains exactly the twelve voice sections plus the modulation VCA.
Its R22 retains the load on EG1's distribution branch; J15 has no normal contact.
Noise, sample-and-hold, wheel and the noise fixture are excluded.

The section-selection function computes reachability through cables' endpoint sections.
It follows transitive connections, excludes disconnected cable pairs and rejects supply cables.
Named tests enforce the exact plain list and those cable cases.
Jack wiring and switched-normal removal remain later documented-patch work.
D28's previous key stays held from 0 to 20 ms and releases over 10 us.
Both envelopes and both VCOs are assessed only after 20.010 ms, before the next press.

On omarchy with ngspice 47, the 25.010 ms gate stops at 5.320112691679 ms.
It reports Timestep too small at j2sk30ao-instance j_vco1_q5, VCO1's reset JFET.
The attempted step is 2.5e-18 s; the smallest saved step is 22.840417057690 ps.
Under a 120 CPU s limit, it reports 1.676180 analysis CPU s and 2710 accepted points.
Dynamic gmin stepping completed; C6 starts at 4.193254589348 V and ends at 4.193254589344 V.
The hold gate also remains near 4.19310929054 V while the key is still held.
Naming Q5 does not identify its root cause.

C6 at 20 ms, post-release settling times, note pitch and complete-note cost are unavailable.
No startup prefix, full note, convergence ladder, half-step proof or preview was started.
No reference or preview setting is proved; provisional options remain unchanged.
docs/work/convergence-d29/README.md records the evidence, costs and native-point diagnostics.
Every deck, log and settings file is retained; native rawfiles and CPU wrappers remain locally and are ignored.
The required workspace test's gate deck and native data match the named gate byte for byte.
That repeat reports 1.802350 analysis CPU s, 2710 accepted points and the same Q5 failure.
Formatting and Clippy pass; required debug workspace tests have 84 passes and that one failure.
The worktree is committed; no part, card, trim, option, protected record, remote or machine setting was changed by the worker.
