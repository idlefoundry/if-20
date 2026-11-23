# Scripts for the reference session of 2026-11-23

These scripts measure the takes for `docs/calibration/reference-2026-11-23.md`. They are copies of `session-2026-11-23/analysis/{osc,eg,filter}` in the capture project, `~/Code/MS20 Reference 2026-11-06` on the Mac (branch `session-2026-11-23`), and they read that project's `takes/`, `manifest.jsonl` and calibration files by relative path. Run them there with the Mac's analysis venv (`/tmp/ms20ui/venv/bin/python`; the plots need matplotlib, run with `/usr/bin/python3`).

- `osc/run_all.py`: oscillators, keyboard, portamento, mixer, MG, noise and voices (about 9 minutes).
- `eg/eg_analysis.py`: envelopes and the VCA. Run `eg/make_tables.py` for the report's tables.
- `filter/analyse.py`: the filters (about 30 s). Run `filter/plots.py` for the figures.

None of them opens an audio device or sends MIDI.
