# Saved states

`state-0.1.0-default.json` and `state-0.1.0-patch.json` are real IF-20 0.1.0 states: the bytes
the 0.1.0 plug-in (commit 188146c, `origin/main` after Wave 2) wrote through its CLAP state
extension, with the CLAP stream's eight-byte length prefix removed (what nih-plug's state loader
reads). Made on Linux x86-64 on 2026-12-06 with a copy of `src/bin/smoke_clap.rs` that saves the state:

- `default`: a fresh instance.
- `patch`: a state edited by hand (LPF CUTOFF 4.2, LPF PEAK 7.5, EG2 HOLD 3.5, VOICES 6, REV 2,
  DRIVE 6 dB, QUALITY HI, an MG triangle cable into LPF CV, and 0.1.0's MIDI learn bindings of CC
  21 on channel 1 to LPF CUTOFF and CC 22 on channel 4 to HPF CUTOFF), loaded into 0.1.0 and saved
  again by it.

`tests/state_v010.rs` loads both into this build.
