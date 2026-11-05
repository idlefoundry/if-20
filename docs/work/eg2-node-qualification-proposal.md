# Proposal: one frozen-bias IC22 node qualification

Prepared 2026-11-05 after the source review and lead's accepted-state addendum.
Status: proposed; no additional simulator invocation is authorized by this file.

The current card is unqualified in the floating shared-node regime identified
by the retained trace. Before changing it or commissioning another whole-circuit
comparison, measure its own local conductance and charge at a recorded bias.
This can falsify the weakly terminated-node hypothesis; it cannot determine the
real chip's capacitance or itself justify a correction.

Allow one stock-ngspice invocation containing one operating-point analysis and
one small-signal AC measurement at 1 MHz of the unchanged IC22 card. No transient,
parameter sweep, alternate bias, model modification, added node capacitor or
retry. Use the actual retained accepted state at 578.046439194340 us, immediately
before the first Newton-rejected attempt. Freeze the package channel terminals,
rails and all three INTERNAL gate voltages from D65's validated rawfile.
Do not substitute the external gate-pin DC voltages for those internal states:
the input R/C makes them different during the original transient. Document the
fixture's ideal bias sources as measurement conditions, not instrument wiring.

At pins 5/9 measure the complex small-signal current per test voltage. Report
conductance and signed equivalent susceptance divided by 2*pi*1 MHz, plus
individual channel gm/gds and gate/body/diffusion capacitance where available.
The review's falsification bounds are 1e-9 S and 0.1 pF; they test H1 only,
not a new fidelity tolerance or a proposed physical component value.
Also retain the exact bias verification, sign convention and fixture inventory.
If the measurement cannot preserve the chosen internal bias, stop and report it.

Use the stock ngspice 47 executable only through scripts/ngspice.sh or the kit,
at nice 19 under idle I/O with the machine-wide slots/shared timing lock.
No research build or logging change, download, package, installation or system
change. Keep physical cards, circuit values, reference targets and old results
unchanged. Keep complete logs, hashes, source identity and resource counters.
No reference pass, full note, audio or automatic follow-up is authorized.
The lead reviews the one measurement and any source request before another step.
