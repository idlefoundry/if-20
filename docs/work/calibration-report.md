The D38 confirmation is blocked by shared previous-note readiness.
The tested code is 1db0644e9bd5d7b4ea98e327cbb2ef94dd43acdf, with D39 and D40.
All new files were made on the Linux workstation with ngspice 47 through the kit's slots.
Gear order 2, default tolerances and the lab's 2 us maximum step were used.
Heavy work ran at nice 19, idle I/O, four Cargo jobs and this worktree's target.
No solver, card, section part, startup wait or measurement guard was changed.

The manual sequence started from Trims::FACTORY and ended before any screw moved.
Initial VCO1 C-1 and C-4 native notes completed but failed shared readiness.
An initial confirming measurement rejected all four VCO1 Cs at the same gate.
Their previous-note period deviations were 0.124482, 0.112884, 0.102557
and 0.090037 percent; adjacent changes were 0.141916, 0.166929, 0.153516
and 0.137597 percent. Both quantities must be at most 0.1 percent.
The C-2 note's held keyboard voltage spans only 5.059 microvolts.
VCO1 has an early qualifying window but fails its final window.
VCO2 has no qualifying window; its final deviations are 0.269794 and 0.351904 percent.
The jitter's cause is unknown. No further diagnostic simulation was added.

The eight 8-foot targets, three keyboard halves and both filters are unconfirmed.
Step 7-2e was not reached; its ten-cent scale checks have no accepted D38 result.
Factory constants remain unchanged because no valid adjustment can be derived.
Calibration.md marks all earlier pitch, filter and scale tables as pre-D38 history.
The reboot interrupted the former slow test; no passing result was claimed.

The midpoint re-derivation ran once to its end: FAILED, 0 passed, 1 failed,
10 filtered out, exit 101, after 551.95 seconds on the Linux workstation.
Its launch load was 4.54, below the requested Windows threshold of 24.
Both VCO1 endpoints fail: vco1_ramp never meets the ten-cycle 0.1 percent limit.
Its candidate remains at midpoints, with no adjustment or scale finding.
The ignored test's adjustment assertions and diagnostic scale reporting are unchanged.
Formatting and Clippy pass; all ten ordinary calibration tests pass.
REQUIRE_NGSPICE=1 debug workspace tests pass: 117 passed, 0 failed, 1 ignored.

Factory failure is target/calibration-d38-sequence/result.json; midpoint failure is
target/calibration-d38-test/result.json and target/calibration-d38-rederive-test.log.
Native notes and startup-finding.json are under target/calibration-d38.
Proposal: include this Factory panel in the lead's convergence cases before a remedy.
For the circuit-plugin skill: a complete native transient can still fail readiness;
retain that failure and provenance rather than accepting old-card calibration numbers.
