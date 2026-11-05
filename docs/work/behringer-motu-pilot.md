# First capture: owner's Behringer clone through MOTU 828

D79 selects this actual instrument as the final sound benchmark. The owner has
identified a Behringer MS-20 clone and a MOTU 828. Behringer K-2 is the likely
product family; exact revision and 828 generation are not yet confirmed. A panel
photo/model label can record that detail with the first take. This is a recording
recipe, not a new model, solver test or terminal-charge measurement.

## Connection and recording

Connect the synth's main audio output to a MOTU 828 line input and select that
single input on a mono audio track. Use the main audio output rather than any CV,
trigger or headphone jack. Record an unprocessed mono WAV at 48 kHz, 24-bit.
Bypass EQ, compression, gates, limiters, amp models, reverb and normalization in
the recorded path, including interface DSP if present. Keep input gain fixed.

Start with the synth volume low. Raise it until the loudest held note peaks roughly
between -18 and -12 dBFS, with no overload indication on either device. Leave gain
and synth volume unchanged for the whole take. A different clean level is acceptable;
this range is a capture target, not a calibrated output measurement. Keep the
existing monitoring level comfortable. Use the owner's normal MIDI/controller
connection; no new CV wiring is needed.

## Simple pilot patch

The numbers below are printed panel positions, not electrical wiper fractions.

| Control | Pilot setting |
|---|---|
| Patchbay | Empty. Audio and usual MIDI/controller connection remain connected. |
| VCO1 | Saw waveform, range 8 feet; mixer level 5. |
| VCO2 | Mixer level 0. |
| Pitch/filter modulation depths | All 0; portamento 0. Leave master tuning as it is. |
| High-pass cutoff / peak | 0 / 0. |
| Low-pass cutoff / peak | 10 / 0. |
| Filter-version switch, if present | Leave at the owner's normal setting and record it. |
| VCA initial gain | 0. |
| EG2 | Hold 0, attack 2, decay 0, sustain 10, release 2. |

If a label differs, photograph the panel rather than guessing at another socket
or changing the instrument internally. The owner can use an already working patch
if needed, provided every setting is photographed; label that take accordingly.

## One take, approximately one minute

1. Record 5 seconds with no note held.
2. Play MIDI note 60 if convenient (octave names vary between DAWs); hold for
   about 10 seconds, release, then wait for the sound to die away completely.
3. Play that same note five times, holding each for about 2 seconds with about
   3 seconds between notes. If a tail lasts longer, wait until it finishes.
4. Keep 5 seconds of silence at the end. Export the raw mono WAV without edits,
   fades or level processing. Manual playing is sufficient for this pilot.

Provide the WAV, a clear panel photo, actual note/controller used, filter-switch
position, approximate warm-up duration and any known modifications. Record the
input channel and any gain/DSP settings. Exact model labels help subsequent setup,
but a second equipment questionnaire is not needed before this pilot.

First review: verify clipping, noise, stable pitch, complete note tails and file
format. Only then request the controlled envelope and filter capture set. This
pilot measures whole-instrument behaviour through the recording chain; it cannot
uniquely identify hidden transistor parameters. Future captures reserve some
repetitions for validation rather than parameter fitting.

## Source lookup and provenance

Manufacturer pages were consulted online on 2026-11-05; no source file was
installed or downloaded into the cache or repository. The Behringer page confirms
the K-2 family and VCO1 saw/8-foot choices. MOTU's manufacturer-hosted original
and current guides identify line inputs and recording facilities. Exact control
names/software menus may differ across revisions, so this recipe uses generic
line-input recording and no generation-specific DSP routing instructions.

- https://www.behringer.com/en/products/0718-AAG
- https://cdn-data.motu.com/manuals/firewire-usb-audio/828_Manual_Win.pdf
- https://cdn-data.motu.com/manuals/usb-c-audio/828_User_Guide.pdf

No capture has been received, analyzed or published. Subsequent listening copies
must use https://[tailnet-host-redacted]:8443/ and be verified from another
tailnet machine, with the original and any derived listening version identified.
