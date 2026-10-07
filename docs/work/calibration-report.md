Calibration has resumed on w/calibration after the lead merged D28 to D32.
The two lab command/module conflicts were resolved preserving both sides.
Calibration now uses voice::deck_for_duration and voice::run_cached directly;
the shared builder holds key 24 for 20 ms, then selects any calibration key.
The shared D31 gate also rechecks cached logs and rejects incomplete homotopy.
A per-deck cache lock protects simultaneous requests for the same note.
The plain voice includes its twelve sections and the connected modulation VCA.

The revised first candidate started storage near -95 microvolts and acquired
4.19454 V by 20 ms, through its own JFET. The previous convergence blocker is
resolved. Both VCOs and both released envelopes pass the shared readiness test.
The first output window had only 17 full amplitude crossings because the
filters were still settling. The trace shows amplitude growing through 600 ms.
The bench now allows 750 ms and ten nominal periods before the same unchanged
20-cycle and 0.1 percent steadiness guards. No solver tolerance was changed.

The revised VCO1 C-1 result is 130.851895 Hz, +0.517548 cents at 8 feet.
That is +0.547701 cents from the previous candidate and still inside two cents.
The other 8-foot, keyboard and filter confirmations are in progress.
The coupled pitch solve is also in progress. It minimises the largest error
in units of each manual bound while keeping both screws in their full travel.
Every proposed solution is checked against the actual circuit, and any missed
C on another scale is added to the joint constraints. All readings are retained.

Seven calibration guard/solver tests pass; the re-deriving test remains ignored
until a complete feasible calibration has been adopted. Workspace Clippy passes.
No factory constants or archive override replacement has yet been committed.
No circuit section part, device card or lead-owned document was edited.
All simulations run on omarchy at nice 19 and idle I/O through the kit slots.

The earlier candidate and its complete report remain in
 target/calibration-first-candidate-range-failure.json and the calibration doc.
New readings are under target/calibration-d32-confirm and calibration-d32-joint.
The final report will replace this progress record when the procedure finishes.
