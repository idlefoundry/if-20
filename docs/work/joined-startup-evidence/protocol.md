# One observation of the retained joined start

The parent is 2c333ad on the Linux workstation. The retained executable deck is SHA-256
cce198e735f4b42dc91ea654972b7c3e5979f3484a512aeb9677403239f6626a.
Its 680 accepted states end at 0.0005780519028110536 s. The last steps shrink
below 10 fs while the saved keyboard storage and modulation outputs barely move.
Neither Q17's terminals nor its charge/current states were saved.

The discriminating question is whether that collapse coincides with an actual
modulation-generator commutation or keyboard hold transition, or instead occurs
while both networks approach smooth states with numerical current/charge noise.
The first explanation predicts a Schmitt sign crossing/output reversal, a JFET
channel-region or gate-junction transition, or a keyboard detector/hold edge
near the onset of shrinking steps. The second predicts no such event, with
shrinking accepted steps and inconsistent or oscillating device currents despite
converging terminal voltages. These predictions locate an event or its absence;
they cannot by themselves establish which rejected Newton iterate failed first.

Make exactly one transient by appending `.save all` and Q17/Q18/J23 device saves
to the retained deck. Preserve every original byte otherwise, including both
original saves, all circuit/model cards, ideal rails, factory trims, 25 C, D28
key waveform, L3 options and `tran 2u 0.3 0 2u`. There is no new debug flag,
probe element, operating-point command, initial condition, load or solver option.
Save vgs, vgd, id, ig, is, igd, gm, gds, ggs, ggd, qgs, qgd, cqgs and cqgd
for each JFET, plus all existing node voltages and branch currents. Check exact
electrical/solver identity and reject extra non-save text in a named test.

Analyse the computed initial state, the 0 to 0.578 ms held trajectory, the final
50 us and last 32 accepted states. Record Q17/Q18 terminal and internal junction
voltages, channel regions, Schmitt input/output signs, gate currents, charges,
and J23/keyboard edge/hold states. Test for region/sign crossings and report
current excursions alongside time steps; do not label a tiny-step slope a
physical bandwidth. Compare every common saved vector/time with the original
to detect observer effects. Preserve partial raw data, log, process status,
solver counters, hashes, exact tool identity, machine, child CPU and wall time.
Check completeness independently of the process status. Stop native work after
this attempt, whether it collapses or completes; no second case is authorised.

The approved ngspice 47 source is read only under
`~/.cache/ms20-sources/ngspice-source/ngspice-47/src/`:
`spicelib/devices/jfet/jfet.c:16-57` defines the available observations and
terminal order; `jfetask.c:69-152` reads device state without changing it.
`jfetload.c:212-339,400-498` defines limiting, channel regions, integrated
charges and the convergence flag. `spicelib/analysis/dctran.c:374-418` dumps
accepted states; `:724-738,897-915` handles rejected steps and the minimum-step
abort. `ckttroub.c:48-96` prints the stored trouble element, not a root cause.
The cached manual sections 11.6.1 and 13.5.85 document save/@device syntax.
Section 12.17.4 describes compile-time step debugging; rebuilding is forbidden,
so failed-iterate histories are unavailable. Saving adds queries and memory/I/O;
identity and common-vector comparison bound, but do not assume away, effects.

The primary service manual page 4, crop 1000 x 770 +2400 +1900 at 300 dpi,
agrees with typed mg.rs: IC14/C22 integrate, IC15.a/R149/R150 form the Schmitt
loop, IC15.b drives Q17 through R151; Q18 takes the opposite drive via R153.
The drawing does not resolve physical JFET channel orientation or gain rank.
No remedy or acceptance claim follows without the lead's separate review.
