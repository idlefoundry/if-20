The matched fixture stops at its first native run under the brief's collapse rule.
Protocol a0aa508 and implementation 4540f5d precede all native work.
The joined control-plus-oscillator L3 transient collapses at 0.578052 ms,
requesting 2.5e-18 s and naming j2sk30ao-instance j_mg_q17.
The final native time is 0.0005780519028110536 s, with 680 finite points and 30 columns.
Only one new diagnostic transient ran. The isolated control and split cases did not run.
The stop ledger prevents further cases; no grid, phase, solver or physical value changed.

The ten complete native sections contain 478 typed parts, checked against their builders.
All downstream input loads represented by the current group builders remain;
the protocol names each boundary and the intentionally omitted filter/output internals.
Both VCOs, ring and mixer remain native, with mixer_two zero and D55 factory trims.
The unchanged D28 held-key source starts at 5 V with no asserted initial voltage or kick.
Initialization uses transient operating-point fallback after all stepping paths fail.
Initial vco1_cv is -0.382198127 V and C6 is -0.382741532 V; both are computed states.
The collapse precedes the 20 ms held check and 70.014 ms readiness deadline.
Readiness fails; periods, ten harmonics, residual, cycles, alignment and timings are unavailable.
The 0.130014 to 0.185014 s window and 58 ppm, 0.1 dB, 0.1 percent and -55 dB targets stay fixed.

No boundary or waveform feature is isolated; the reported trouble device is not a proved cause.
Further evidence would need to distinguish initialization from the nonlinear event at the failure,
including local terminal/current and iteration behaviour absent from the existing saves.
No such experiment was launched. D58, D59 and full-note acceptance remain unresolved.
No WAV, waveform export or filter/output note was made.

failure-audit.json retains all initial/final saved states and the actual operating-point path.
Raw/deck caches are outside git at /home/idlewile/.cache/ms20-chain-joined/native/joined-L3.
Hashes, tool and resource counters are retained in docs/work/chain-joined-evidence.
The only diagnostic used omarchy/ngspice 47, nice 19, idle I/O, shared slots and timing lock.
It used 1.241936 s of child CPU and 1.329894 s wall; ngspice analysis time was 1.2958 s.

Fmt and all-target offline Clippy pass. Debug workspace tests pass: 168 passed,
one existing ignored and exactly the three authorized exclusions named in checks.json.
All 18 example tests pass, including the four named new fixture and stability tests.
All 15 Python checks pass; checks.json names their commands, tests and hashed logs.
Commits a0aa508, 4540f5d, 5b7349b and 986833f retain the protocol, implementation,
recorded stop and verification. The evidence index is chain-joined-evidence/result-index.json.
