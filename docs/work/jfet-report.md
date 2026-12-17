The worker merged w/convergence at 203d200 into w/jfet in 198ed59.
All work and simulations were made on the Linux workstation with ngspice 47, nice 19 and ionice class 3.
The shared simulator slots and timing lock were used; Cargo was offline with four build jobs and its own target.
No source was downloaded and no protected record, other card, part, trim, option, other branch or remote was edited.

All three original decks reproduce their recorded failure time and accepted-point count with terminal probes added.
L2 J23 fails 40.997561 ms after key release, with VGS -9.261595 V, VGD -5.069712 V and gate current -14.408151 pA.
Its gate changes only 0.154330 nV over the final microsecond; no key event or strong forward conduction occurs there.
D28 F1 is only 2.014 mV forward biased with femtoampere gate current; D29 Q5 is reverse biased and grounded at its gate.
The observed terminals do not establish the root cause merely because a diagnostic names the JFET.

The cached Toshiba sheet specifies a 1 nA reverse-leakage ceiling, but no forward-gate curve or separate contact resistances.
Its unranked drain curves cannot uniquely identify RD and RS for nominal O and GR; the dashed source resistors are external.
The single revision gives each 2SK30A terminal a generic 1 ohm resistance, with independent electrical assumption tests.
IS remains generic 1e-14 A and passes the sheet's independent leakage ceiling; the fixed level 1 forward law is separately tested.
ngspice level 1 has no adjustable N; no unsupported coefficient was added and no data-sheet resistance is claimed.

The revised L2 deck completes 300 ms with no simulator warning or error, 450221 accepted and 87484 rejected points, and 187.626 CPU s.
Its finite full-coverage, ideal-rail, exact-log and pre-key startup guards pass; C6 at 20 ms is 4.193254589329 V.
The revised historical D28 and D29 decks still collapse at F1 at 0.271041 ms and Q5 at 5.401782 ms.
Those decks retain their historical photocoupler laws and are not the present production voice.
The worker stops after this one revision under the remaining-collapse rule; no additional remedy or rung was tried.

All 102 required debug workspace tests pass, including all 31 device tests; formatting and workspace Clippy pass.
docs/work/jfet/README.md holds terminal measures, exact decks, logs, CSV tails, provenance limits and reproduction instructions.
The lead must decide whether to accept the generic contacts and resume the convergence study; no reference setting is claimed.
