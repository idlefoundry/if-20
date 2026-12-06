# Play a stereo chord

## Sub-features

- Enable Poly and play a three-note chord.
- Compare chord levels across both filter revisions in LO and HI. Stress ten voices in REV 1 in both quality modes.

## How to get to it (user POV)

Insert Ohr on a stereo instrument track. Turn on Poly, play overlapping MIDI notes, and monitor both channels. Use Voices to select ten voices for the higher-load case.

## Driving it with smoke_clap

Run the common CLAP recipe. Inspect `3-note POLY stereo chord` for peak and maximum channel difference. Retain the revision chord-level comparisons and the `LO POLY x10` and `HI POLY x10` budget, channel RMS and stereo difference lines. Require clean completion so failed render, finite-sample, level, stereo, or budget assertions remain visible.

## Gotchas

Channel difference and signal level establish stereo output during the chord. To verify individual pitches or voice stealing, use a separate host journey with note-specific measurements. Timing measurements need an idle host.
