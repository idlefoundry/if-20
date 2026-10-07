Calibration stopped on omarchy with ngspice 47, on branch w/calibration.
No factory constants were adopted. Trims::default remains at midpoints;
voice::Setup keeps its frozen archive overrides until calibration can finish.

The first candidate passed every C at 8 feet after two pitch/keyboard passes,
with the second unchanged. Worst errors were +1.353111 and +1.217848 cents.
Keyboard screws stayed at 0.5; the worst halving error was 0.0960852 percent.
Filters passed at 500.057970 Hz and 500.055445 Hz. Section 7-1 cites power.md.
That candidate then failed C-1 at 32 feet: 32.931327 Hz, +12.034810 cents.
Its positions and all before/after readings are in docs/circuit/calibration.md.

The low/null solver now checks both unchanged low-key bounds, 2 and 10 cents.
Its bisection stopped at VR1 fraction 0.17094121594283512 and VR2 at 0.1875.
On the 32-foot panel all three operating-point homotopies failed. The fallback
initial storage was -95.2349 microvolts and KBD CV OUT was -26.6767 microvolts.
The kit rejects those warnings. The failing deck and log are identified in
docs/circuit/calibration.md. Lab solver settings and device cards belong to
the convergence study, so the worker stopped under the brief's scope rule.
Alternate trim-pair feasibility remains unproved; other scales are unmeasured.

The committed implementation has the manual panels, screw mapping, cached
voice benches, secant/bisection solving and measurement gates. Bench fixes
cover previous-key startup, 15 ms key acquisition, EG2 decay, serialized time
rounding, enough previous cycles at 32 feet and secondary output crossings.
No section part, device model or simulator tolerance changed. The C labels
assume scientific C3 to C6 at 8 feet, equal temperament with A at 440 Hz.
VCO2 uses its drawn 16-, 8-, 4- and 2-foot scales. The voice has twelve sections.

Final REQUIRE_NGSPICE=1 debug workspace tests passed: 85 passed, one ignored.
Formatting and workspace Clippy with warnings denied passed. The required
factory_adjustments_are_rederived_and_match_stored_trims test was run once;
it reproduced the convergence failure in 218.16 seconds, with one failed test.
Logs are target/calibration-rederive.log and calibration-final-workspace-tests.log
under target. Measurements and rawfiles are under target/calibration-full.
All heavy work used nice 19, idle I/O, four Cargo jobs and the kit's slots/lock.

The lead should include the failing deck in the convergence study, then finish
calibration, adopt constants and replace the archive voice::Setup overrides.
For the circuit-plugin skill: a valid previous-key operating point at one
setting does not establish validity across scales and trim positions.
