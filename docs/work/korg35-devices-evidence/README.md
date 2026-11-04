# Korg35 device and filter evidence

All files in this directory were made on omarchy, using ngspice 47 at nice 19
and idle I/O priority through the kit's four shared slots and timing lock.
No source PDF or rendered crop is committed. The owner supplied the PDFs;
main's D48 manifest already records them. SHA-256s checked before reading are
84167aadf44bb3dbad0b53134422c399125c30875db37e3e2c875b047a845010 for 2SC1623.pdf,
4480cde80eba30b1ed2a1c0ca1ae71ecc802996d3cc9ad0b410132a2d9cee40b for 2SA812.pdf,
and 300d4047bf3b78b0f2ea6024c49a824e9710a66aa80dd351d36cc182ec0fd77b for 2SK94-NEC.pdf.

NEC TC-1481C pages 1 to 4 and D17119EJ2V0DS00 pages 1 to 3 were read in
crops no larger than 1000 by 800 pixels. NEC's 2SK94 printed pages 441 to
443 were also inspected. Its total channel-resistance curve does not identify
separate contact resistances. D48 therefore applies D32's GS 1 ohm contacts.
The proposed L5/M5 choices include the sheets' nominal hFE 200. Neither the
Korg35 drawing nor the sheets identify the rank Korg selected.

At 25 C, VT is 25.6926 mV. IS follows IC divided by the Early factor and
exp(VBE / VT), including the finite terminal drops. BF follows nominal hFE
with the Early and high-injection corrections. NPN VAF about 44 V follows
IC / hoe minus VCE, using the page 3 graph's hoe about 20 uS at hfe 200;
PNP VAF 29.7 V uses the page 3 stated hoe 28 uS at IE 1 mA. IKF 0.3 A and
0.2 A reproduce the respective page 2 gain rolloff. The tests use independent
curve-reading intervals, not targets calculated from model fields.

With GS junction potential 0.75 V and grading 0.33, CJC is Cob multiplied
by (1 + reverse voltage / 0.75 V) to the power 0.33. NPN CJE follows Cib
about 20 pF at VEB 0.1 V. PNP CJE remains GS because no input-charge curve
is supplied. TF is solved with depletion charge present, using the unity
short-circuit common-emitter current-gain crossing at exact IE 10 mA and
VCE magnitude 6 V. The emitter current fixture returns the collector supply
to ground, independently of its emitter-referenced voltage servo.

Saturation constrains combinations of resistances and reverse beta, rather
than identifying them separately. With GS BR 4 and RE 0.3 ohm, NPN RB
7.5 ohm and RC 0.73 ohm reproduce the two sheet saturation voltages. PNP
RC 1 ohm reproduces VCE(sat); its RB 7.5 ohm also falls in the VBE(sat)
curve interval, but remains GS. Reverse beta is checked at 0.4 V forward
collector-base bias, limiting the Early-effect correction, with its original
2 percent GS budget. No BJT avalanche or temperature law is qualified.

The 2SK94's original junction values and the added contacts measure Ciss
12.923591 pF and Crss 2.715646 pF at the unchanged qualification bias.
The feedback-capacitance miss has an identified cause: finite source contact
resistance feeds the gate charge through transconductance. Increasing CGS
by 1 pF changes these terminal figures by 0.944312 and 0.008458 pF;
increasing CGD by 1 pF changes them by 0.302856 and 0.302854 pF.
Solving this two by two system for the unchanged 13 pF and 2.6 pF targets
gives CGS about 11.11283 pF and CGD 8.27463 pF. No test tolerance changes.
VTO, BETA, LAMBDA, PB and gate IS remain unchanged.

`netlists-before.json` was captured by a temporary example compiled against
w/block-chain commit 48ac382 before any model edit. Its named regression
covers every section's element text and every other library definition;
only IC9 and IC10 instantiate the three changed models. Unused definitions
are still emitted in each common library, which is why those three unused
lines also differ in otherwise unaffected decks.

The existing uniform-study command has a bounded `korg35-filters` phase.
`MS20_KORG35_SOURCE_STUDY` names the original uniform study, including its
private cache. It verifies each retained failure record, body hash, input hash,
solver, replay rates and machine before replacing exactly three model lines.
The four cases form one batch through the existing voice runner and kit slots.
Each native trace is allowed to run continuously for its recorded 0.3 seconds.
The phase does not launch a ladder if any batch member fails. If all complete,
it selects the recorded upstream source only when that source reproduces the
exact revised fixture, then uses the existing receiving ladder and grid proofs.
It stops before the output stage. Unlimited uniform runs use the shared slots
on a busy machine; the older bounded studies retain their load-average gate.

The implementation is f514cb8; the bounded study runner is cb61f0f. From this
checkout, the recorded command was run with CARGO_BUILD_JOBS=4,
CARGO_TARGET_DIR=/home/idlewile/.cache/ms20-target-korg35-devices,
REQUIRE_NGSPICE=1 and MS20_KORG35_SOURCE_STUDY set to
/home/idlewile/Code/ms20-circuit-w-block-chain/docs/work/block-chain-uniform-study.
The command is `cargo run --offline -p ms20-lab --bin ms20-lab -- block-chain-uniform korg35-filters docs/work/korg35-devices-evidence`, under nice 19 and ionice class 3.
`fixture-checks.json` independently compares all four executable decks, including
analysis commands: exactly the three permitted model lines differ in each.
Every other byte has a common SHA-256. The named replacement unit test also
rejects missing or duplicate model definitions. `filter-command.log` retains
the command's output; individual folders retain full simulator logs and records.
Dense executable decks and raw files remain in the ignored cache, with their
SHA-256s in the records. Analysis CPU time excludes slot waiting; wall time includes it.

All 33 device tests, the section/library regression and the study unit tests pass
in `device-tests.log`. The first workspace attempt stopped before a chain run
at the historical load precheck; `workspace-tests-load-gate.log` retains that
identified admission failure. Commit 919ba9f adds the explicit
`MS20_CHAIN_SHARE_SLOTS=1` admission option for bounded chain checks. It keeps
the old default precheck, rejects a nonfinite load, and preserves all four slots,
the timing lock, priorities, CPU bounds and numerical settings. The final workspace
command also sets that option, as D48 requires sharing the busy machine.

The four members all collapsed, as recorded in `outcome.json`. L3h now names
high-pass Q4 rather than the old low-pass Q4; the diagnostic times are unchanged.
The phase stopped without a receiving ladder or any further filter experiment.
The required workspace command exits 101 in `patches.rs`: two patch-cache tests
reach that runner's old load precheck, and the retained-evidence test rejects
the old deck hash after the permitted model changes. No new manual-patch
simulation started. Updating all fourteen gate records would require a separate
validation task after the four-case stop, so these assertions and records were
left intact. The full workspace suite is not green, and later binaries were not
run after its fail-fast exit. Fmt, clippy and the targeted qualification pass.
The full simulator logs retain their original trailing spaces and final blank
lines so the recorded byte hashes continue to identify the original output.
