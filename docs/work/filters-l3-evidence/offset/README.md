D54 supersedes the L3 fallback. The lead's clarification, given before A started,
uses a common 0.25 us control offset for the cure, ladder, half-step proof and
both members of every control and audio grid pair. This holds the other input
fixed, including between the 1 MHz and 2 MHz audio grids. No note simulation ran.
The unused 240 ms and note fixtures are retained in the parent evidence directory.

pair-input-audit.json retains hashes from the actual written decks for all four
preliminary and chosen grid pairs. Removing only each pair's prescribed variable
PWL sources leaves identical executable bytes. Both audio pairs have byte-identical
control replays at 0.25 us; both control pairs retain the exact audio replay.
The L1 half-step pair retains every replay and the complete circuit body, with
only the analysis maximum step halved.

The existing native interval integration is generalised to offset knot centres.
Every mean integrates the unchanged native trace between neighbouring knot
midpoints. The first cell begins at zero and the last ends at 0.3 s. Control
knots are k / control_rate + 0.25 us, strictly inside the run, with no added zero
or endpoint knot. Ngspice holds the first and last mean outside those knots.
Audio knots and means remain unchanged. The first and last control cells can
therefore have unequal widths; every interior cell retains its uniform width.

The named written_offset_decks_keep_every_control_knot_more_than_one_picosecond_from_audio
unit test writes and reads complete replay decks for all four 100/200 kHz control
and 1/2 MHz audio pairs, checks every written knot, and rejects injected coincident
and 1 ps separations. Preparation repeats the same check on each actual fixture.
The named offset_interval_means_cover_the_native_window_and_reject_invalid_inputs
test checks the means against exact linear integrals, boundary coverage, and
invalid offsets, missing vectors, NaN and short input. The zero-offset path keeps
the original writer; preparation requires exact original replay reproduction.

Run study.py A through nice 19 and ionice -c3. It runs only the L3q cure. If A
collapses, its time and device are recorded and no continuation can start.
Only after A completes, study.py B runs the unchanged continuation's L3e baseline,
its independent 100/200 kHz and 1/2 MHz grid pairs, then L1, L3, L3h, L3q, L5 and L6.
The complete cure supplies the identical L3q rung without a second simulation.
The first independent candidate meeting D40/D47 must also pass its half step.
An identical completed half-step rung is reused; L1's own half step is run if needed.
Both grids are proved again at the chosen setting. No solver setting is altered.
A miss is retained, never answered by tightening a tolerance or an unbriefed run.

The stop audit starts afresh at A. Each failed run or unresolved candidate/grid
comparison enters experiments.json once. Passing comparisons reset that count;
three consecutive misses block all further launches. The output stage and VCA
cuts are outside this continuation. No full note or full-chain reference is proved.
Full logs, wait4 child CPU, wall time, raw hashes, fixture hashes and exact commands
remain here; dense decks and raw files remain in ignored cache/. Every run records
its actual offset, grid rates, solver and minimum written knot separation.

ProtocolTests.test_three_distinct_misses_stop_duplicates_do_not_count_and_a_pass_resets
checks deduplication, reset before the threshold, the exact three-miss stop, and
that a later cached pass cannot restart a stopped audit or launch a new case.
ProtocolTests.test_one_collapsed_rung_does_not_abort_the_prescribed_ladder checks
that one recorded collapse still permits the next rungs, including L5 and L6,
while the complete cure supplies L3q without another simulator launch.

native-source-audit.json records the actual native raw-file hashes and identities
against the retained D51 manifest. Both control vectors and the mixed audio source
agree exactly with that earlier record; the source traces were not regenerated.

The private cache/retained-inputs directory also keeps exact copies of both native
input caches and the original D49 L3q deck. retained-input-copies.json records their
original and copied paths and hashes. The copied study preserves the original
record and cache-directory layout for the preparation example's STUDY argument.

results.json indexes all twelve completed offset runs and the four passing L1
proofs. L1 is qualified only for the 0.3 s single-VCO filter fixture. The lead
requested a timing-lock pause after the final audio run; that run finished
normally, and only no-lock measurements and reporting followed. No further
simulation or timing-lock work starts until an explicit lock free instruction.
The requested pause is recorded in lead-requested-pause.json and is excluded
from the experiment stop audit.
