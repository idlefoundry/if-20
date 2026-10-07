The twelve typed voice sections join through their shared nets and drawn normals.
The main output is the volume wiper with the two 4.7k phones loads.
KLM-128's noise, sample-and-hold, modulation VCA and wheel remain pending;
of these, the absent modulation VCA omits its load on EG1's J15 branch.
No section part, model, protected record, other branch or remote was changed.

Commit 93e6916 joins the voice and ports the earlier audio conversion.
Commit bbbedb2 adds the bounded note command, measurements and startup guard.
Commit ba35e6b explicitly rejects invalid cycle swings and pitch periods.
The patch and provisional trims are the archive's defaults at 2c66ae6,
with every position and the intended trims recorded in voice/README.md and JSON.

The measured runs in voice/ use ngspice 47 on omarchy, ideal rails, no .ic,
Gear order 2, a 2 us maximum step and otherwise default tolerances.
The 5 ms run takes 0.640600 CPU s, accepting 2537 points.
The 50 ms run takes 5.593540 CPU s, accepting 25044 points.
The rates are 128.12 and 111.8708 CPU seconds per second of silent startup.
Both have a minimum accepted step of 20 ns at zero and a 120 CPU second cap.
The preliminary target/voice-prefix runs took 0.607602 and 5.313790 CPU s
with the same counts; these are not oscillating-note cost measurements.
Uptime, exact decks, logs, options and smallest steps are retained.

The simulator converges, but the note's pre-key startup condition fails.
The unpressed operating point stores -2.85987 V at the keyboard's C6 behind
J23 and IC5; keyboard CV remains -2.855122 V through 50 ms.
Both VCO converter outputs are near their positive limit and neither ramp
cycles after the 1 uA kick. The VCO1 post-kick range is only 0.474 uV.
This is not a timestep-collapse failure; no tolerance was tightened.
The command stops before pressing the key, as the brief requires steady swing.
No full note, WAV, output pitch, attack, decay or release measurement exists.
Computing the operating point with a held key, then releasing it at zero,
is a proposed initial-key condition for the lead, not an applied remedy.

All 59 workspace tests pass with REQUIRE_NGSPICE=1 in debug.
Formatting and workspace Clippy with all targets and warnings denied pass.
The new seven tests enforce joining, invalid data, the missing tool, startup,
WAV format and measurements against a known 500 Hz carrier and envelope.
The full-note export path has not been exercised by a simulated note.
