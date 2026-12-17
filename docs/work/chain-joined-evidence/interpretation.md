# The matched fixture stops before comparison

Protocol a0aa508 and implementation 4540f5d precede the only new native
transient. The first case, joined-L3, collapses at the logged 0.578052 ms,
with a requested step of 2.5e-18 s and j2sk30ao-instance j_mg_q17 named.
The final saved time is 0.0005780519028110536 s. No isolated-control or split
case was prepared or simulated. The stop ledger blocks both remaining cases.
There is no repeated transient, additional grid, rung, initial state or phase.

The fixture contains all ten current control and oscillator sections, with
478 typed parts. The section element hashes are in joined-L3-fixture.json.
The inventory regression checks each native element's complete line against
its typed builder, including device identities, terminal wiring and values.
It also checks every retained external input-load element against the current
group builders. The split regression checks that the oscillator circuit and
load stay identical and only the accepted replay's time grid is offset.
The latter is an offline fixture test, not a simulated split comparison.

The circuit runs from the existing ideal rails and unchanged L3, at 25 C,
with current D55 factory trims and the SingleVco panel. Both VCOs, their native
ring and mixer are present. Mixer_two is zero. The joined circuit replaces
the control group's pitch-load substitutes with the complete native VCOs.
The passive filter-control sums, VCA-control input resistors and mixer input
load remain as the group builders represent them; the protocol lists every
part and boundary. Filter and output internals are intentionally absent.
No acceptance claim extends to their active loading or feedback.

The operating point follows failed dynamic gmin, true gmin and source stepping,
then successful transient operating-point fallback. Saved initial vco1_cv is
-0.38219812746839305 V and C6 is -0.38274153174080866 V; the hold gate is
-5.642079719701725 V. The D28 key source is 5 V and remains held throughout
the partial trace. The collapse precedes D28's 20 ms held check and 70.014 ms
readiness deadline. These initial values do not themselves establish a fault;
D28 allows the computed state to settle through the held key.

failure-audit.json retains all initial and final saved native states, the
complete printed operating-point table and homotopy path. The partial rawfile
has 680 points, all 30 columns finite, with a 2 us maximum saved step. The
native readiness record is explicitly failed and all requested measurements
are unavailable, including cycle sequences, alignment scale and offset and
unaligned diagnostics. No period, timing, harmonic or residual pass is claimed.
D40/D47 and the 0.130014 to 0.185014 s window remain unchanged.

The local joined setup therefore cannot supply the matched comparison as run.
No particular electrical boundary or waveform feature is isolated. Q17 is the
reported Newton trouble device, not a proved cause. The earlier pitch-input
fixture's recorded 0.578063 ms collapse is nearby in time but used a different
fixture; that resemblance is not a causal identification. The saved partial
trace cannot establish whether initialization, coupled-device dynamics or a
numerical interaction produced this collapse. There are no replay sources in
the joined deck, so it supplies no new replay residual evidence.

A further diagnosis would need evidence that distinguishes the homotopy state
and held-key trajectory from the specific nonlinear event where Newton fails,
including local terminal voltages/currents and iteration behaviour around the
failure. The current saves and printed failure do not provide that evidence.
Obtaining it would need a separately reviewed brief; no new run is proposed
as an automatic retry. The lead should review this stopped result before
changing setup or commissioning further native work. The old whole-L1 failure,
D59 mixer residual and complete-note acceptance remain unresolved.

The executable deck, log and raw hashes are in joined-L3.json; native files
remain outside git at ~/.cache/ms20-chain-joined/native/joined-L3.
The run used the Linux workstation and ngspice 47 at nice 19 under idle I/O priority through
scripts/ngspice.sh, its four slots and shared timing lock. Wait4 child CPU is
1.241936 s, wall is 1.329894 s, and ngspice's separate analysis counter is
1.2958 s. The process returned zero despite the abort; the retained log gate
classified it as collapsed and prevented continuation.
