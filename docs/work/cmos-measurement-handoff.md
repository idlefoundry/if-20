# Proposed MC14007 measurement handoff

This is the next evidence request from D76, not authorization to buy parts, arrange
an external service, change a model or run another simulation. Equipment and access
are still to be established. Keep each package's results separate.

## Samples and records

Use two or three identified MC14007UB packages if available. Photograph markings
and record maker, date code, provenance and temperature. Prefer Motorola-era parts
for the vintage claim; keep any current ON part as a separate comparison. Record
instrument models, calibration status, connection diagram, bias accuracy, probe
loading and open/short fixture corrections. Do not pool unlike parts into one curve.

## Minimum measurements

| Measurement | Conditions to record | Question answered |
|---|---|---|
| Capacitance and leakage at pins 5 and 9, measured separately | Reverse bias over 0 to 15 V relative to substrate pin 7; pin 14 at 15 V; both adjoining channels off. Record every other terminal bias, AC amplitude, 1 MHz impedance and fixture de-embedding. Include a gate-input Cin check and DC leakage at 15 V. | Magnitude and bias dependence of local terminal charge; bounds on off-state leakage. |
| Transfer of each N device on pins 3/4/5 and 10/9/12 | Drain-source bias 0.1 V; gate sweep relative to source; source-substrate bias 0, 2.5 and 5 V. Record source/drain orientation and avoid forward-biased junctions. | Effective threshold, low-field strength, off-state current and body-bias dependence. |
| One N and one P output-current family | Gate drive 5, 10 and 15 V relative to its source, covering the sheet's near-rail and mid-swing points. Record substrate and unused-terminal biases. | Channel-law shape and independent N/P strength, rather than a single anchor fit. |

The experimentalist must supply the full pin-level fixture before measurements.
The table is not a complete wiring diagram, especially for isolated terminal
capacitance. Separate pin/package/protection contributions cannot be inferred
without those biases and fixture corrections.

## Data kept out of the parameter fit

Reserve a measured inverter switching response with 50 pF external load and a
recorded 20 ns input edge, including instrument/probe load. Also reserve a transient
of the isolated IC22 arrangement with pins 5/9 joined and floating. Record the
same initial biases and stimuli used to build its model fixture; do not load the
shared node silently with a normal oscilloscope probe.

Keep full time series/curves, units, uncertainty and repeatability, not only fitted
parameters. Predict the reserved observations before evaluating a joined voice.
Set prospective targets using measured uncertainty and unit spread; published hard
limits remain gates. An acceptance rule for the floating-node waveform must be
written before that observation is used to judge a candidate. D74's original
protocol, failed verdict and stopped ledger remain unchanged. No bench equipment,
parts or measurement result is assumed to exist merely because this plan exists.
