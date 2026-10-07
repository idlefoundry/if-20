The calibration run is still in progress on omarchy, on branch w/calibration.
Its current log is target/calibration-full-replay.log, its measurements are under
target/calibration-full/measurements.jsonl and its rawfiles are in that
directory's hashed cache. The result file is written at the end of each pass;
until then it can describe the preceding attempt. No factory defaults are adopted.

The worker added the manual's panel settings, electrical screw mapping, full
voice note benches, secant/bisection adjustments and a slow ignored test that
re-derives and compares positions in the procedures' units. The initial state
is now explicitly Trims::MIDPOINT. No section part or device model changed.
The manual's C labels are assumed to be keyboard ordinals C3 to C6 at 8 feet,
in equal temperament with A at 440 Hz, as the archive's provisional convention.

Four opening measurement issues have identified causes and bounded fixes.
A directly held C-2 operating point failed homotopy and left storage near zero;
the notes now hold previous key 24 at the operating point, then release/press.
The hold network takes about 15 ms to acquire a changed key; CV uses 80 to 90 ms.
EG2's actual decay distorted low-C output phase; pitch uses its later steady tail.
Serialized endpoint rounding of 2.85e-14 s is handled by the validated final
timestamp. The 32-foot lead-in now allows twelve nominal previous-note cycles;
50 ms would provide fewer than ten. Its regression check passes. No simulator
tolerance, part value or model was changed.

Midpoint baselines are VCO1 C-1 at 141.838067 Hz and C-4 at 1132.740345 Hz;
VCO2 C-1 is 145.965211 Hz and C-4 is 1165.124557 Hz. The keyboard's worst
halving error is 0.0961564 percent, inside 0.1 percent at midpoint positions.
Both VCOs pass every C at 8 feet after the first ordered pitch/keyboard pass;
the largest errors are +1.353111 cents for VCO1 and +1.217848 for VCO2.
The keyboard screws remain at 0.5; its largest error is 0.0960852 percent.
Both filters pass: high-pass at 500.057970 Hz and low-pass at 500.055445 Hz.
The worker stopped only its verified first 32-foot child to replace the short
lead-in. The cached replay, other scales and confirming pass remain pending.
Section 7-1 cites power.md. No candidate is adopted.

The debug workspace suite passed with REQUIRE_NGSPICE=1: 83 passed and one
ignored. Formatting and workspace Clippy with warnings denied passed. The added
timestamp regression also passes; the calibration suite has five passed tests
and one ignored slow re-derivation. The slow test has not been run yet.
All builds use a separate target directory, four Cargo jobs and idle I/O;
all simulations use the kit's slots and timing lock at nice 19.
