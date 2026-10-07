The lead's D37 and D35 are merged into w/calibration.
R169 is 4.3k; EG2 reaches full sustain. No section part or card was edited here.
The approved joint screws are Trims::FACTORY and the voice's defaults.
All archive trim overrides are removed; six unrelated screws remain at midpoint.
The confirming manual sequence takes one whole pass with no screw movement.
All eight 8-foot Cs pass two cents; the largest error is +1.508085 cents.
The largest successive keyboard half error is 0.062491 percent, below 0.1 percent.
High-pass is 500.354657 Hz. Low-pass is 500.912573 Hz, below the 1 Hz error bound.
VR8 therefore stays at 0.38037253712937785; D35 changes its reading by -0.460069 Hz.
High-pass changes by +0.319681 Hz from its revised-card replay.

Every C at every available scale is tabulated beside ten cents in calibration.md.
Of 31 steady readings, 30 pass and VCO1's 32-foot C-1 is +10.408412 cents.
VCO2's 2-foot C-4 has an unsteady mean of -3.260392 cents, not an accepted pitch.
Its period spread is 0.159526 percent; the saved VCO2 ramp also varies.
Both are findings for the lead's checks table; their physical cause is unknown.
No extra tuning target or looser measurement tolerance was introduced.

Every run uses the lab's shared D28 start, D31 gate and current solver.
The highest scale note exceeded 1200 CPU seconds and completed with 3600 allowed.
The CPU-limited test attempt was interrupted; its output is retained separately.
The next attempt supplies completed notes to the final ignored test's cache.
Its former scale-steadiness assertion is replaced by reporting under D37.
The final ignored re-derivation is still running from electrical midpoints.
It checks exactly the eight 8-foot Cs, three halves and two filters.
Scale steadiness is reported; short, nonfinite and invalid native notes fail.
Ten ordinary calibration tests and all 112 debug workspace tests pass.
Formatting and Clippy pass. The workspace has one slow test ignored by default.

All files are made on omarchy at nice 19 and idle I/O through the kit's slots.
Native notes are under target/calibration-d37/cache, with the confirming record
in target/calibration-d37-findings/result.json and final test output in
target/calibration-d37-rederive-final-test.log. No lead-owned document was edited.
For the circuit-plugin skill: distinguish adjustment targets from later checks,
and retain a check's unsteady measurement as a finding without accepting it.
