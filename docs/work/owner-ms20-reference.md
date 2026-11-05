# Reference capture from the owner's MS-20 clone

The owner has a faithful MS-20 clone and has chosen matching this unit's sound as
our final benchmark (D79). The owner identifies a Behringer clone and MOTU 828
(D80); exact model revisions are not yet confirmed. The first capture recipe is
[behringer-motu-pilot.md](behringer-motu-pilot.md).
Prepare repeatable captures from this actual unit, with every setting recorded.
No separate MC14007 packages or bench equipment are available. The isolated-chip
handoff remains a separate evidence path.

D79 supersedes the frozen brief's original-units-only restriction for this owner's
clone. The existing service-manual transcription remains the circuit baseline;
record any differences found in this clone before proposing model changes. Its
faithfulness is the owner's description, not an independently established topology.
Use measured behaviour and listening comparisons against this unit for the final
sound benchmark; label the source as this clone. Preserve the earlier original-unit
recordings and their provenance. Numerical capture/acceptance rules will be written
before scoring; D79 does not re-score failed device or solver checks.

## First session, after identifying the instrument and recording chain

Start with one short dry main-output recording and a photograph of the complete
panel, including patch sockets and all control positions. Record instrument model,
approximate age, any known repairs/calibration, warm-up duration, key played,
interface/recorder, input mode, sample rate, bit depth and any processing.
Do not open the instrument or adjust internal trimmers for this session.

Use one oscillator, a steady waveform and zero modulation, with filters opened
and resonance low. Capture a held note and its release, then several repeated
presses of the same key with space between them. Record the actual settings;
these are not assumed to equal electrical wiper fractions in the simulation.
Use the D80 pilot recipe and record the model labels/filter-switch position with
the first panel photo; finalize later captures from that evidence.

Use an unprocessed lossless WAV at the recorder's native sample rate (48 or
96 kHz if available), with clipping avoided and gain fixed within a take. Keep
silence before and after the notes and preserve the full release. Retain the
original file; derive listening copies separately. Establish the main-output
connection after the recorder is identified. CV/trigger jacks are not audio inputs.

Check that first file's pitch stability, signal-to-noise, clipping and processing
before asking for a larger set. Then capture controlled EG2 attack/decay/release
variations and repeated/retriggered notes, changing one control at a time and
keeping companion panel photographs. Reserve some repetitions for validation.

## What these recordings can establish

Measure pitch, octave spacing and normalized main-output amplitude timing using
the existing recording-analysis methods where applicable. Output amplitude timing
includes the envelope, VCA, filters and recording chain; it is not a direct voltage
measurement of EG2. No absolute output-level comparison follows from unknown gain.
One unit's repeatability is not manufacturing spread, and manual key timing is not
a precise trigger reference. State those uncertainties in any future comparison.

Instrument recordings cannot uniquely identify internal junction capacitance,
body-effect parameters or the cause of a numerical collapse. They can test a
candidate's observable behaviour and help reject explanations inconsistent with
this unit. No model revision, new simulation or target change follows automatically.
Identify the clone maker/build, filter implementation and any known modifications
from available external documentation or owner knowledge. Its measured sound is
the chosen final benchmark even if its implementation differs from the baseline.
Record those differences explicitly rather than attributing them to vintage parts.

Hash and retain owner-supplied originals with provenance when provided. No file
has been received or measured yet. Publish any resulting listening previews on
https://[tailnet-host-redacted]:8443/ and verify from another tailnet machine.
