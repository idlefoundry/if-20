# D29 connected-voice gate

The worker merged local main at 5ff3eb1 in 4e357b6, then implemented D29 in
be789cb. The plain deck contains exactly the twelve voice sections and
the modulation VCA. R22 retains its EG1 distribution-branch load; J15 has
no normal contact. Noise, sample-and-hold and wheel, and the noise fixture,
are absent. No typed part, card, trim, rail or solver option was changed.

`voice::sections` takes cables' endpoint sections and computes reachability
from the plain thirteen sections, including transitive connections. A cable
between two otherwise disconnected modules does not join either to the
voice. Supply-section cables are rejected because the voice has ideal rails.
The plain deck calls this function with no cables. Actual jack wiring and
switched-normal removal remain the later documented-patch builder's work.
The exact plain list, disconnected cables and transitive reachability are
enforced by named tests in [the check record](checks.md).

D28's start is unchanged: key 24 stays held from 0 to 20 ms, releases over
10 us, and startup confirmations are measured after 20.010 ms. The moved
five-millisecond gate requests 25.010 ms; its next press at 70.010 ms is
outside the requested interval. The default patch and archive trims are
unchanged. Both runs below are debug tests on the Linux workstation with ngspice 47 at
nice 19 under `ionice -c3`, through the kit's four slots and shared timing
lock, under a 120 CPU s limit.

| Run | Requested duration | Result | Analysis CPU seconds | Accepted points | Rejected points | Last saved time | Smallest saved step |
|---|---|---|---|---|---|---|---|
| Named gate | 25.010 ms | Failed at VCO1 Q5. | 1.676180 | 2710 | 40 | 5.320112691679 ms | 22.840417057690 ps at 5.320110871074 ms |
| Workspace gate | 25.010 ms | Same Q5 failure. | 1.802350 | 2710 | 40 | 5.320112691679 ms | 22.840417057690 ps at 5.320110871074 ms |

The log names `j2sk30ao-instance j_vco1_q5`, VCO1's reset JFET, in
`Timestep too small`, with an attempted step of 2.5e-18 s. Dynamic gmin
stepping completed and the transient started. The failure precedes the
previous key's release at 20 ms. C6 starts at 4.193254589348 V and ends
at 4.193254589344 V; its saved range is less than 5e-12 V. The hold gate
starts at 4.193109290541 V and ends at 4.193109290537 V. The saved keyboard
hold does not show a collapse. Naming Q5 does not diagnose its root cause.

C6 at 20 ms is unavailable: the lab's interpolation rejects the incomplete
coverage. Post-release settling times, note pitch, output-envelope timings
and complete-note cost are unavailable. The worker stopped at this gate,
without starting a startup prefix, full note, convergence ladder, half-step
proof, trapezoidal check or preview measurement.

The [deck](gate/circuit.cir), [log](gate/ngspice.log),
[settings and native-point diagnostics](gate/settings.json) and
[named-test output](gate-tests.log) retain the failed gate. Its rawfile and
CPU wrapper remain locally and are ignored. The settings were recovered
without a new simulation using the lab's existing raw reader and tested
statistics, step, slope and voltage-measurement functions. The diagnostic
window is 5.300 to 5.321 ms, restricted to saved voltage nodes; it does not
observe Q5's internal terminals. The fastest saved node is vco2_ramp at
18.374176 kV/s, which does not establish the cause at VCO1 Q5.

The required workspace test repeats the same failed gate, with a deck and
native data matching byte for byte. Its [simulator log](workspace-gate.log)
records that run's cost. Formatting and Clippy pass. Required debug workspace
tests finish with 84 passes and this one gate failure; no other test fails.
