# CMOS qualification at parent 3a369f3

Stopped after one evidence-derived candidate failed source qualification.
Six baseline and six candidate device invocations completed on the Linux workstation, stock
ngspice 47, nice 19, idle I/O, four shared slots and the shared timing lock.
The dedicated target/cache are the two paths specified in the brief.
No second candidate, joined fixture, full note or audio export ran.

Source targets and the complete fixture were committed before native work as
f2d64da. Both MC sheets and TI proxies rehash against the manifest. The frozen
protocol preserves hard limits and printed-precision typical intervals.
The source-note correction in cmos-qualification-evidence/ records that MC14007
page 5 specifies the same 20 ns edge already used by every deck; no rerun occurred.
The 5 V propagation table/formula conflict and dynamic-current limits remain explicit.

Baseline input loading is 9.961359 pF, beyond the MC 7.5 pF maximum.
Its 5 V near-rail drive is 0.477101 mA, below the 0.51 mA minimum.
Typical drive, transfer and switching anchors also miss.
Baseline results and the offline candidate derivation were committed as 710d2bc.
Candidate 1 changes only Cin to 5 pF and effective KP to the respective 15 V
10/8.8 mA anchors, retaining generic VTO, LAMBDA, protection and charge assumptions.
It measures 4.995759 pF and 10.000000/8.800000 mA at the selected 15 V points.
All declared hard bounds pass, but typical transfer, low-voltage drive and timing
gates still fail. This KP/Cin candidate is insufficient; targets stay fixed.
Both frozen-stack cases give 6.000033803e-12 S and zero local capacitance.
Junction/body charge remains unidentified; no physical capacitor follows from Cin
or switching intercepts. No clamp was removed and no convergence fit was made.

Candidate cards remain outside the default library and every circuit instance.
The adoption inventory includes EG1 IC19, EG2 IC22/IC23 and ESP IC4; keyboard is excluded.
Defaults, physical values, trims, solver rungs, D40/D47 targets and old fingerprints
are unchanged; no changed-card calibration or reference acceptance is claimed.
Failure evidence, cache audits and the durable stop ledger are committed as b1cc16d.
Full logs/raw data remain in ~/.cache/ms20-cmos-qualification; committed JSON retains
source/deck/model/tool hashes, native counters, measurements and every verdict.
Formatting and offline Clippy pass. Required debug workspace tests pass: 168 passed,
one existing ignored calibration test, three authorized patch exclusions; the explicit
example test and eleven script tests pass, including mutation and missing-tool checks.
Next: lead review of the channel-law and unidentified terminal-charge evidence gap
before any adoption or joined diagnostic; the current qualification does not authorize it.
