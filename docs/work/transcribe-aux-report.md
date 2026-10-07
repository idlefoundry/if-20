# Auxiliary transcription report

The task stopped incomplete on omarchy on 2026-10-07 under the brief's three-experiment rule.
The cause of the ESP operating-point warning was not established; no tolerances were changed.

Five provisional sections contain 172 typed records: Noise 23, SampleHold 18,
ModulationVca 17, Wheel 3 and ExternalSignalProcessor 111. The existing parts command emits
all five tables, but their pages, table tests, inventory checks and equivalence test are unfinished.
The ESP gain, band-pass, envelope, trigger and frequency-to-voltage measurements are not done.
The functional C5 analysis is not done, so no installed value or erratum is claimed.

The transcription applies T2, T3, T5, T7, T11, T12 and T13, and retains T6's printed C5
150 nF with the named EqualCapacitorAlternative at 15 nF. These fixes lack an equivalence gate.
Service PDF page 6, 300 dpi, crops 1000 x 700 +1600 +450 and +3500 +480 confirm R4
470 ohm and the photocell directly on IC3 pin 6, with R14 in the feedback path.
Crops 1000 x 700 +200 +1820 and 1000 x 650 +1150 +1820 confirm VR7's midpoint
connection, C16 on the output side, and C5 printed 0.15. No new reading disputes the reviewer.
TR3's emitter and the absent 22k semi-fixed inventory entry remain open as the review states.

The named each_auxiliary_section_converges_for_five_ms test accepts 5765 noise points,
2539 sample-and-hold points, 2526 modulation VCA points and 2508 wheel points, each over 5 ms.
It rejects the ESP warning even though ngspice 47 writes 2508 points through 5 ms.
The baseline warns at x_esp_ic2_b.s during source stepping. External comparator Newton
starting guesses move the warning to x_esp_ic2_d.s; additional internal-state guesses move it
to x_esp_ic2_c.s. Neither identifies a cause. Both sets of guesses were removed.
The three logs remain under target/aux-runs in directories starting 0e668e32, 1c9ff0a0
and 6a566939; each directory holds circuit.cir, ngspice.log and plot0.raw.

Proposed A19 uses seed 19800120, 192 kHz Gaussian knots, a 63-tap Hann-windowed low-pass
at 20 kHz and an uncalibrated 3.5 mV standard deviation in series with the breakdown junction.
Linear interpolation retains spectral images; revisit its spectrum and amplitude at calibration.
Proposed A20 infers IC2 supplies at +15/-15 V and IC4 at +15 V/ground; revisit with board evidence.
Proposed A21 splits the centre-tapped wheel into equal 5k halves; revisit against its +/-5 V figure.
VR3's unspecified ESP taper is retained without assigning a letter; its position is electrical.

Formatting and strict workspace clippy pass. REQUIRE_NGSPICE=1 cargo test --offline
--workspace --no-fail-fast passes 45 tests and fails only the auxiliary convergence test at ESP.
The commits are f8d5b6e for typed parts and e660299 for the benches and failing ESP gate.
