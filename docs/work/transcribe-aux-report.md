# Auxiliary transcription report

Resumed on the Linux workstation on 2026-10-07. All independent transcription work is finished.
Five sections contain 172 typed records, with generated pages and tables checked part for part.
The literal equivalence table consumes every reviewed auxiliary and archive ESP element both ways,
under one node renaming; every permitted change names T2/T3/T5/T6/T7/T11/T12/T13 or D15/D18.
Named tests in aux_equivalence.rs and aux_tables.rs enforce mapping, table, class and pin checks.

The C5 analysis in docs/circuit/esp.md favours .015 as intended and .15 as a printing erratum,
from the equal-section natural frequencies, but retains printed 150 nF and the named 15 nF alternative.
The manual does not define its cutoff criterion; neither composite -3 dB range matches its figures.
There is no new disagreement with the review. TR3's emitter, VR2's absent 22k inventory entry,
and the drawing's two four-gang 100KC controls against the list's one remain open with crops.

Every external ESP node has a DC path, including every comparator input and collector.
IC2.b is off at the reached operating point, with its collector held at +15 V through R31 10k.
The exact warning names x_esp_ic2_b.s, the card's internal state, not a floating collector.
Its only DC conductance is behavioural; source stepping may remove it at zero source strength.
Propose a physical 430 ohm resistor from s to vn and a target/430 behavioural source instead.
That preserves the full-strength state equation; the homotopy cause remains a hypothesis.
The shared comparator card is unchanged. The lead should test the proposal before adopting it.

All five 5 ms standalone runs now pass. The ESP exception checks exact message, node, order,
completed source recovery and normal exit; every other warning/error, NaN and short run fails.
Preamp gain, both C5 cutoff responses, burst envelope/trigger and five whole-block tone outputs
are tabulated beside the manual in esp.md, with named tests and Linux workstation cache evidence.
The burst gives ENV 4.059 V, decay 21.958 ms against R3/C1's 22 ms, and trigger 5.097 V to ground.
CV tracks 50/100 Hz at 4.028 mV/Hz; at 500/1000/2500 Hz the default filter prevents crossings.
Converter-wide tracking remains unvalidated: full wide-band and series-input fixtures warn at
x_esp_ic2_a.s; an archive-style isolated stage warns at x_esp_ic2_c.s. All are rejected by the gate.
That failing line ended; no initial conditions, guesses, tolerances or additional nodes were accepted.

Proposed A19 uses seed 19800120, 192 kHz Gaussian knots, 63 Hann-windowed taps at 20 kHz,
and uncalibrated 3.5 mV standard deviation in series with breakdown; interpolation retains images.
Proposed A20 infers IC2 +15/-15 V and IC4 +15 V/ground supplies, pending original-board evidence.
Proposed A21 uses two equal 5k wheel halves; its drawn rails and manual +/-5 V remain unreconciled.
Formatting and strict workspace clippy pass; REQUIRE_NGSPICE=1 cargo test --offline --workspace
--no-fail-fast passes 60 tests. Commits f8d5b6e/e660299 establish parts and short benches;
631227a completes equivalence/pages/classes; 623a37b records the gate and measurements.
