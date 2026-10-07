Calibration has resumed under the lead's D37 instruction, after merging main.
The merge also brings D35: R169 is 4.3k and EG2 reaches full sustain.
The approved joint pitch and keyboard settings are now Trims::FACTORY.
Voice::Setup uses those defaults, with all archive trim overrides removed.
The D35 low-pass reading is 500.912573 Hz, within the 1 Hz target.
VR8 therefore stays at 0.38037253712937785. High-pass is 500.354657 Hz.
The full confirming procedure starts from the supplied joint solution.
An independent derivation starts from midpoint trims and shares its cache.
Every simulation uses the shared D28 startup, D31 gate and current lab solver.

D37's acceptance covers all eight 8-foot Cs, the three keyboard halves,
and both 500 Hz filters. Every available scale is reported beside ten cents;
an outlying scale measurement does not fail the adjustment or re-derivation.
The ordinary target test rejects short, nonfinite and outside readings.
The voice-default test rejects a return of the archive overrides.
Nine calibration tests pass, with the slow re-derivation still ignored.
Parts inventory commands and tests explicitly use midpoint trim positions.

All eight 8-foot Cs and all three halves pass with no screw movement.
All-scale findings and the single ignored test are still running.
The highest VCO2 scale note exceeded the original 1200 CPU-second allowance.
It is repeated unchanged under a 3600 CPU-second allowance in the shared runner.
The workspace suite previously passed 111, with one ignored, and is rerunning
after that allowance change.
Formatting and Clippy also pass.
All files are made on omarchy, at nice 19 and idle I/O through kit slots.
Native notes and result files are under target/calibration-d37 and
target/calibration-d37-rederive; each cache hit repeats the shared gates.
No device card, section part or lead-owned document was edited by this worker.
For the circuit-plugin skill: separate the manual's adjustment targets from
its subsequent checks, and retain every check as a measured finding.
