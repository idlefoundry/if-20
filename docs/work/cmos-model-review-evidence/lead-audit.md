# Lead acceptance audit

Reviewed baad9be on the Linux workstation, 2026-11-05. All four sheet hashes and all six repository
input hashes in provenance.md match. The nine offline tests pass again at nice 19
under ionice -c3, with Python bytecode writing disabled. A full repeat of
`offline_constraints.py fig34-curves.json` reproduces constraints.json structurally
exactly. No simulator invocation, Cargo build, download or model change occurred.
The lead also rendered and inspected complete MC14007 pages 3 and 4.

Accept the source/model assessment with these corrections made directly in the
report and findings:

- Zero feasible pairs concerns finite threshold/resistance grids, one beta midpoint
  per member and lambda 0.01, separately for RS and RD. It proves no universal
  impossibility claim for continuous or more general MOS1 models.
- Ratios of separate minimum specifications do not represent the current ratio of
  a single device, and cannot disprove a channel law. The current candidate meets
  the hard limits. Typical-characterization discrepancies remain a different issue.
- Off-rail source bias establishes a missing body-effect qualification, not its
  measured magnitude or a demonstrated cause of the joined failure.
- Exact PDF coordinates quantify the drawing, not silicon precision. The plotted
  origins, line drafting and ambiguous labels limit physical use of those values.
- Cached evidence does not identify a qualified replacement card. This does not
  erase the conditional KP/Cin fit already derived in D74 or qualitative evidence
  for unequal N/P behaviour, terminal junctions and body effect.

The recommendation is to obtain real-device measurements before claiming a
physical correction. cmos-measurement-handoff.md makes the data request concrete;
it is not an equipment purchase, external communication or native-run approval.
The prospective target-policy proposal remains a proposal. No gate is widened,
no failed result rescored and the native stop ledger is not reset.
