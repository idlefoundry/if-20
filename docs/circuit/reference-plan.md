# The reference set's plan

This is a plan of 88 notes, not a rendered reference. Its default is the owner's
manual's Normal Setting, page 9, stored as `patches::manual()[0]`; it supersedes
the archive's convenient default only for this planned set. The current trims
remain Trims::FACTORY. D41 calibration and the second convergence study must
finish before the preview or exact reference is rendered. No solver is chosen
here, and no trim is changed.

## The common note-length rule and cost

Every row uses rule L. Hold the new key for 0.5 s, then run release until the
output is 60 dB below that note's peak or for 1 s, whichever comes first.
Confirm the threshold remains crossed over the tail; never accept a single
beating null as release. Thus the played portion is from 0.5 to 1.5 s long.
An intentionally silent setting runs the 1 s tail and records that pitch and
a relative release threshold are unavailable; it does not pass those measures
on NaN. This is a plan; its output-release guard still belongs to the renderer.

Let p_i be the measured startup duration for row i: a held previous note under
D28, its release, then the envelope and oscillator guards. Do not infer p_i
from the short 25 ms gates. In particular, PORTAMENTO 10 in the UFO still has
C6 at -0.251427 V at 20 ms; it needs a settled held-note start before rendering.
If a patch overrides keyboard CV or the triggers, its controller supplies the
note's onset and the physical initial-state conditions are recorded explicitly.
The closed momentary-switch row operates J31 as the key's trigger, pressing for
0.5 s and releasing it. The open row remains untriggered. Both record that the
opened J27 normal prevents the physical key from triggering the envelopes.
That contact schedule is planned here; the existing static Panel is not yet a
button-schedule renderer.

For a released, sounding note, define tau_i as the first confirmed -60 dB
release time after key-off. Its simulation duration is
`T_i = p_i + 0.5 + min(tau_i, 1)` seconds, capped at 4 s.
A startup that cannot fit this bound is reported as a finding before export;
the required settling is not shortened. The CPU estimate for every row is
`r T_i`, where r is the study's eventual measured CPU seconds per simulated
second. `timing.md` currently gives r about 320 on the Linux workstation. Each row's maximum
allowance is therefore `4 r`, currently 1280 CPU seconds. A provisional
p_i of 0.070 s with a full 1 s tail gives `1.570 r`, currently 502.4 CPU seconds
or 8.37 CPU minutes per row. That is a sizing example, not a promise about
portamento, slow envelopes, CV overrides or the sample-and-hold's cost.

The total cost is `r sum(T_i)`, no greater than `352 r`: 31.29 CPU hours at
r = 320. The illustrative 1.570 s budget gives `138.16 r`: 12.28 CPU hours.
These estimates are CPU time, not wall time or parallel slots. Use the kit's
machine-wide slots and the timing lock; do not divide a simulation into fixed
chunks. Re-measure r at the chosen solver setting, and measure the patched
cases separately before assigning their final CPU limits.

Export the played portion, recording its absolute start offset and p_i in
JSON. At 96 kHz, mono 32-bit float, 1.0 = 1 V at SIGNAL OUT, the maximum
88 x 1.5 s is 50,688,000 PCM bytes, about 48.34 MiB, plus WAV headers and JSON.
The startup and native rawfiles remain in the hash-addressed run cache, outside
the reference's WAVs; otherwise the 4 s bound would allow more than 100 MB.
There is room under 100 MB for metadata and the listening preview. Do not
normalise the reference; remove DC only in the preview, as the brief requires.

## Coverage and reuse

The 28 continuous controls in the voice and its wheel are varied one at a time
at electrical fractions 0, 0.5 and 1, under D16/A5. These are electrical sweeps;
the manual's mechanical A positions retain their separately stated generic law.
One existing Normal Setting row covers each point already equal to its default.
This avoids replaying 27 duplicate defaults: the control group has 57 new notes
and the one shared default covers all 84 control/position requests.
The manual's other 13 patches stay distinct even when some settings overlap.

Both waveform selectors and both scale selectors have all four positions,
with their default positions covered by Normal Setting. Both momentary-switch
states are covered through a documented trigger cable. POWER off and the
headphone amplifier are outside the voice; the former is a boundary, the latter
is excluded by D4. The keyboard uses keys 0, 12, 24 and 36, the service manual's
C-1 through C-4. Key 24 is already the default, so there are three additional
keyboard notes. These four keys span the instrument's three octaves; they do
not claim a sweep of all 37 contacts.

The patch-panel modules enter through Steam locomotive and Pink noise through
EXT SIGNAL IN (noise), S/H sound (sample-and-hold plus pink noise and MG clock),
Delayed vibrato and Modulation wheel (MVCA), the wheel's charts, and the two
momentary-trigger rows. A wheel varied without cables cannot affect SIGNAL OUT;
its functional connection is separately covered by the manual patches.

| Group | New notes |
|---|---|
| Normal Setting. | 1 |
| Continuous controls, with default points reused. | 57 |
| Waveform and scale selectors, with default positions reused. | 12 |
| Other manual patches, including KLM-128 modules. | 13 |
| Other C keys across the keyboard. | 3 |
| Momentary trigger, open and closed. | 2 |
| Total. | 88 |

`reference_plan_covers_controls_selectors_manual_patches_keyboard_and_button`
checks the count, unique names, every requested control fraction, every selector
position, every manual entry, the four C keys and both contact states. Rule L
and each row's cost are also checked as plan fields; this does not assert an
unimplemented renderer or budget guard.

## The notes

Each row's key is the zero-based contact in the 37-key keyboard. RangeOne's
ladder fractions 1, 2, 4, 8 select 4, 8, 16, 32 feet; RangeTwo's select
2, 4, 8, 16 feet. All changes are around Normal Setting, except rows naming a
manual patch. The electrical fraction and the original manual reading are both
kept in that note's eventual settings JSON.

| Name | Group | Patch or single change | Key | Length rule | Estimated CPU seconds |
|---|---|---|---|---|---|
| normal | Default | normal | 24 | L | r T_i |
| portamento-middle | Control | normal; Portamento = 0.5 | 24 | L | r T_i |
| portamento-maximum | Control | normal; Portamento = 1 | 24 | L | r T_i |
| mastertune-minimum | Control | normal; MasterTune = 0 | 24 | L | r T_i |
| mastertune-maximum | Control | normal; MasterTune = 1 | 24 | L | r T_i |
| interval-minimum | Control | normal; Interval = 0 | 24 | L | r T_i |
| interval-maximum | Control | normal; Interval = 1 | 24 | L | r T_i |
| pulsewidth-middle | Control | normal; PulseWidth = 0.5 | 24 | L | r T_i |
| pulsewidth-maximum | Control | normal; PulseWidth = 1 | 24 | L | r T_i |
| mixerone-minimum | Control | normal; MixerOne = 0 | 24 | L | r T_i |
| mixerone-middle | Control | normal; MixerOne = 0.5 | 24 | L | r T_i |
| mixertwo-minimum | Control | normal; MixerTwo = 0 | 24 | L | r T_i |
| mixertwo-middle | Control | normal; MixerTwo = 0.5 | 24 | L | r T_i |
| pitchmg-middle | Control | normal; PitchMg = 0.5 | 24 | L | r T_i |
| pitchmg-maximum | Control | normal; PitchMg = 1 | 24 | L | r T_i |
| pitcheg-middle | Control | normal; PitchEg = 0.5 | 24 | L | r T_i |
| pitcheg-maximum | Control | normal; PitchEg = 1 | 24 | L | r T_i |
| hpcutoff-middle | Control | normal; HpCutoff = 0.5 | 24 | L | r T_i |
| hpcutoff-maximum | Control | normal; HpCutoff = 1 | 24 | L | r T_i |
| hppeak-middle | Control | normal; HpPeak = 0.5 | 24 | L | r T_i |
| hppeak-maximum | Control | normal; HpPeak = 1 | 24 | L | r T_i |
| hpmg-middle | Control | normal; HpMg = 0.5 | 24 | L | r T_i |
| hpmg-maximum | Control | normal; HpMg = 1 | 24 | L | r T_i |
| hpeg-middle | Control | normal; HpEg = 0.5 | 24 | L | r T_i |
| hpeg-maximum | Control | normal; HpEg = 1 | 24 | L | r T_i |
| lpcutoff-minimum | Control | normal; LpCutoff = 0 | 24 | L | r T_i |
| lpcutoff-middle | Control | normal; LpCutoff = 0.5 | 24 | L | r T_i |
| lppeak-middle | Control | normal; LpPeak = 0.5 | 24 | L | r T_i |
| lppeak-maximum | Control | normal; LpPeak = 1 | 24 | L | r T_i |
| lpmg-middle | Control | normal; LpMg = 0.5 | 24 | L | r T_i |
| lpmg-maximum | Control | normal; LpMg = 1 | 24 | L | r T_i |
| lpeg-middle | Control | normal; LpEg = 0.5 | 24 | L | r T_i |
| lpeg-maximum | Control | normal; LpEg = 1 | 24 | L | r T_i |
| eg1delay-middle | Control | normal; Eg1Delay = 0.5 | 24 | L | r T_i |
| eg1delay-maximum | Control | normal; Eg1Delay = 1 | 24 | L | r T_i |
| eg1attack-middle | Control | normal; Eg1Attack = 0.5 | 24 | L | r T_i |
| eg1attack-maximum | Control | normal; Eg1Attack = 1 | 24 | L | r T_i |
| eg1release-middle | Control | normal; Eg1Release = 0.5 | 24 | L | r T_i |
| eg1release-maximum | Control | normal; Eg1Release = 1 | 24 | L | r T_i |
| eg2hold-middle | Control | normal; Eg2Hold = 0.5 | 24 | L | r T_i |
| eg2hold-maximum | Control | normal; Eg2Hold = 1 | 24 | L | r T_i |
| eg2attack-middle | Control | normal; Eg2Attack = 0.5 | 24 | L | r T_i |
| eg2attack-maximum | Control | normal; Eg2Attack = 1 | 24 | L | r T_i |
| eg2decay-middle | Control | normal; Eg2Decay = 0.5 | 24 | L | r T_i |
| eg2decay-maximum | Control | normal; Eg2Decay = 1 | 24 | L | r T_i |
| eg2sustain-minimum | Control | normal; Eg2Sustain = 0 | 24 | L | r T_i |
| eg2sustain-middle | Control | normal; Eg2Sustain = 0.5 | 24 | L | r T_i |
| eg2release-middle | Control | normal; Eg2Release = 0.5 | 24 | L | r T_i |
| eg2release-maximum | Control | normal; Eg2Release = 1 | 24 | L | r T_i |
| mgrate-minimum | Control | normal; MgRate = 0 | 24 | L | r T_i |
| mgrate-maximum | Control | normal; MgRate = 1 | 24 | L | r T_i |
| mgshape-minimum | Control | normal; MgShape = 0 | 24 | L | r T_i |
| mgshape-maximum | Control | normal; MgShape = 1 | 24 | L | r T_i |
| volume-minimum | Control | normal; Volume = 0 | 24 | L | r T_i |
| volume-middle | Control | normal; Volume = 0.5 | 24 | L | r T_i |
| volume-maximum | Control | normal; Volume = 1 | 24 | L | r T_i |
| wheel-minimum | Control | normal; Wheel = 0 | 24 | L | r T_i |
| wheel-maximum | Control | normal; Wheel = 1 | 24 | L | r T_i |
| waveformone-noise | Selector | normal; WaveformOne = Noise | 24 | L | r T_i |
| waveformone-pulse | Selector | normal; WaveformOne = Pulse | 24 | L | r T_i |
| waveformone-triangle | Selector | normal; WaveformOne = Triangle | 24 | L | r T_i |
| waveformtwo-ring | Selector | normal; WaveformTwo = Ring | 24 | L | r T_i |
| waveformtwo-pulse | Selector | normal; WaveformTwo = Pulse | 24 | L | r T_i |
| waveformtwo-square | Selector | normal; WaveformTwo = Square | 24 | L | r T_i |
| rangeone-1 | Selector | normal; RangeOne = 1 | 24 | L | r T_i |
| rangeone-4 | Selector | normal; RangeOne = 4 | 24 | L | r T_i |
| rangeone-8 | Selector | normal; RangeOne = 8 | 24 | L | r T_i |
| rangetwo-1 | Selector | normal; RangeTwo = 1 | 24 | L | r T_i |
| rangetwo-2 | Selector | normal; RangeTwo = 2 | 24 | L | r T_i |
| rangetwo-8 | Selector | normal; RangeTwo = 8 | 24 | L | r T_i |
| synth-bass | Manual | synth-bass | 24 | L | r T_i |
| organ | Manual | organ | 24 | L | r T_i |
| parallel-thirds | Manual | parallel-thirds | 24 | L | r T_i |
| voice | Manual | voice | 24 | L | r T_i |
| pitch-bend | Manual | pitch-bend | 24 | L | r T_i |
| steam | Manual | steam | 24 | L | r T_i |
| ufo | Manual | ufo | 24 | L | r T_i |
| horn | Manual | horn | 24 | L | r T_i |
| violin | Manual | violin | 24 | L | r T_i |
| sample-hold | Manual | sample-hold | 24 | L | r T_i |
| delayed-vibrato | Manual | delayed-vibrato | 24 | L | r T_i |
| wheel-vibrato | Manual | wheel-vibrato | 24 | L | r T_i |
| pink-audio | Manual | pink-audio | 24 | L | r T_i |
| keyboard-key-0 | Keyboard | normal | 0 | L | r T_i |
| keyboard-key-12 | Keyboard | normal | 12 | L | r T_i |
| keyboard-key-36 | Keyboard | normal | 36 | L | r T_i |
| momentary-switch-false | Button | normal; J31 to J27; button_pressed = false | 24 | L | r T_i |
| momentary-switch-true | Button | normal; J31 to J27; button_pressed = true | 24 | L | r T_i |

## What is left out

ESP knobs, the ESP guitar charts on pages 40 and 41, audio-input recordings,
SQ-10 sequencing, a second synthesizer and external LFOs wait for the audio-input
or multi-instrument stage under D4. ESP already has its separate block checks.
The uncredited handwritten Ocarina appendix on page 42 is inventoried in
patches.md but is not treated as Korg's factory patch. Fifth-interval, moving
wheel, ensemble-level and swept-rate variants mentioned in the text are not
additional full notes; the corresponding controls and the drawn chart's chosen
setting are already represented. All 37 keys, every cable permutation,
alternative S/H inputs, and every simultaneous extreme are left out to keep
this near 80 notes. The four C notes, switch positions, continuous sweeps and
fourteen manual patches give the brief's first set; further gaps can be added
only after its numeric reference budgets are known.
