The one authorised frozen-bias OP/AC invocation completed on stock ngspice 47.
Protocol and runner were committed as e83e96f before the invocation.
The model is byte identical to the retained CD4007 card; no model value changed.
All twelve frozen node voltages match the recorded 578.046439194340 us bias.
Package channel terminals and internal gates were frozen independently.
The ideal sources absorb the original gate R/C history; this is a local qualification.
The test port joins pins 5 and 9, with AC 1 V phasor at 1 MHz and all other biases AC zero.
Admittance is minus the voltage-source current divided by its port voltage.
Measured conductance is 6.000033803132965e-12 S, about 166.666 gigaohm.
Measured signed equivalent AC capacitance is zero at this frozen bias.
Both mn2 and mn3 have zero gm and gds in OP and AC results.
Their bulk junction capacitances are zero. Nonzero gate/body charge elsewhere
in the card does not supply local shared-port susceptance in this fixture.
The 1e-9 S and 0.1 pF falsification bounds are not crossed: H1 is not falsified.
This quantifies the current card's weakly terminated shared-node regime.
It does not establish the first nonlinear mechanism, a real-chip capacitance,
a transient-Jacobian history, a correction or any reference acceptance.
No transient, bias sweep, alternate model, added capacitor or second invocation ran.
The durable allowance is consumed; no automatic follow-up is authorized.
The native cache is ~/.cache/ms20-eg2-node-qualification on the Linux workstation.
Record, fixture, source/log hashes and the measurement are retained in the evidence directory.
The invocation used the wrapper's slots/lock at nice 19 under idle I/O.
Child CPU was 0.013858 s and wall time 0.020703 s.
Four named Python tests pass; formatting and diff checks pass.
Rust, library, model and Cargo sources are unchanged; no additional workspace
simulations were run for this Python-only fixture and report.
Next, source a defensible junction/body-charge representation before proposing
any change to the card. Do not choose capacitance merely to make convergence pass.
