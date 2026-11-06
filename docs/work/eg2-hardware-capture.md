# Targeted EG2 observation on the owner's K-2 MK II

The owner asked to include the best available test for the unresolved part. The
part is the EG2 CMOS network, IC22/IC23 in the service-manual transcription. The
model leaves the IC22 pins 5/9 shared node with essentially simulator gmin and no
local charge when adjoining channels cut off. Its role in the joined failure and
real-chip junction/body parameters remain unproved (D68 through D77).

## Question and scope

Use the accessible envelope outputs to measure the actual instrument's hold/decay
and retrigger behaviour. This supplies an observable constraint on any future
candidate. The shared node is not exposed at the patchbay; this test does not
measure its capacitance or distinguish a unique transistor correction. A running
instrument is not a reproduction of the solver's computed startup trajectory.
No opening the case, internal probing, guessed capacitor or SPICE run is included.

Keep the established oscillator, filter, envelope order. Make this the first
ENVELOPE block, before optional general envelope takes; reserve about 5 minutes
for three one-minute recordings and control changes. If severely time-limited,
record A and B, then retain C for another session. Envelopes are also recorded
during all oscillator/filter takes, so preserve those original files.

## Connections and settings

Use D81's existing wiring: EG1, EG2, EG1 reversed and EG2 reversed on ES-6 A
inputs 1 to 4, KBD CV on input 5 and MG on 6, plus main audio on 828ES Analog 1.
ES-3 outputs remain unpatched. Confirm DC coupling and a held-envelope plateau
first; AC-coupled returns cannot establish envelope droop. Preserve raw samples;
ADC full-scale-to-volts calibration has not been measured. Use the ordinary ES-6
input range, with no input high-pass, effects or normalization.

Set VCO1 saw at 8 feet, mixer 5, VCO2 mixer 0, HP cutoff 0, LP cutoff 10, peaks
and all modulation depths 0, FILTER 1, VCA initial gain 0. EG1 delay/attack/release
all 0 and unchanged across takes, providing a fast response proxy alongside EG2.
Panel numbers below are photographed mechanical settings, not electrical fractions.

| Take label | EG2 hold | Attack | Decay | Sustain | Release |
|---|---|---|---|---|---|
| EG2-A-fast | 0 | 0 | 0 | 10 | 0 |
| EG2-B-history | 0 | 0 | 5 | 5 | 5 |
| EG2-C-hold | 5 | 0 | 5 | 5 | 5 |

Choose D in MS20 Record.command for each. All notes are MIDI 60 at fixed velocity.
The first note starts at 3 s and lasts 5 s. The next notes start after nominal
release gaps of 20 ms, 200 ms and 2 s. A pair of 100 ms notes has another 20 ms
release gap. The final note is released at 25 s; recording continues to 60 s.
These times describe the 120 BPM MIDI schedule; actual DIN/synth response timing
must be inferred with uncertainty, not assumed sample-exact from the schedule.

## Review before any model change

Check finite, unclipped, complete channels and DC plateau first. Compare the
normalized direct/reversed EG2 trajectories, observed attack/hold/decay/release
intervals, starting level at each retrigger and repeatability. Use EG1's fast
response and main audio as companion observations, not an exact trigger-voltage
reference. Record anomalies before assigning them to the synth; exclude input
blocking, clipping, clock loss and recorded MIDI faults as explanations.

Keep part of the observations for validation. A hardware/software difference must
be reported with panel, unit and recording-chain uncertainty. Do not fit internal
capacitance from one envelope curve or re-score D74. If a release is still changing
at 60 s, label it incomplete and plan a longer capture rather than claiming a tail
endpoint. Native correction work needs a separate evidence-backed brief.
