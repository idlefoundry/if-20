# Correction to the frozen protocol's source interpretation

MC14007UB/D page 5, figure 5 explicitly specifies a 20 ns input edge between
10 and 90 percent, with CL and the supply-current measurement shown. The frozen
protocol incorrectly says that this sheet omits the edge. The complete page was
inspected after the device runs. Every committed deck already uses that exact
20 ns edge (25 ns full-swing linear PULSE), so this corrects the source attribution
and removes the claimed missing-edge limitation, without changing any fixture,
target, measurement or verdict. No case was repeated. The original protocol is
retained byte-for-byte so its recorded hashes remain independently verifiable.

Both MC sheets therefore directly support the switching-edge condition. The
MC14007 5 V tPLH table/formula discrepancy remains (60 versus 110 ns). Dynamic
current's formula does not specify frequency; the protocol records the 1 MHz
fixture and measured currents without claiming exact typical-current qualification.
Neither figure 5 nor the source/sink curves identifies pin 5/9 junction charge.
TI CD4007 pages 1/2 and CD4069 pages 8/9 were also rendered and inspected:
they retain the older 10 pF loading/protection provenance, not MC-family proof.
