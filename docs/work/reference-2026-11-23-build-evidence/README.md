# Evidence for the reference build `REFERENCE_2026_11_23`

Written by `crates/ms20-lab/examples/reference_2026_11_23_fit.rs` on omarchy, ngspice 47 through
plugin-kit-spice's slots, 2026-11-23. See `../reference-2026-11-23-build-report.md`.

- `fit-*.json`: the fits (`fit-cutoff`, `fit-peak`, `fit-level`, `fit-mg`, `fit-porta`, `fit-pw`, `fit-eg`,
  `fit-vca`): each block's grid over its pot's electrical fraction and, per mark, the fitted fraction and the
  simulated value. `fit-pw` and `fit-peak-*` stop at mark 8 (PW) and give marks 9 and 10 by rule (PEAK);
  the report's tables give the final marks. `fit-eg-*` are the EG grids (EG2's with the 100 us step cap);
  the shared law is derived from them in the report. `fit-vca-early-oy` is the early VCA with the drawing's
  other Q19 rank (R126 680K in R124's place).
- `verify-*.json`: every mark of each law with the knob set by its dial mark through the committed
  tables (`verify ref LAW`; `verify ref-rev2 cutoff-lp-rev2`), against the measurement. `verify-peak7` is
  the cross-check at PEAK 7 and other CUTOFF marks.
- `probe-*.json`: single runs: PINK with C2 22, 18 and 18.7 nF; EG2's attack end with R181 43K
  (`eg2lv-drawing*`), 39K (`d91-39k-*`, ATTACK fraction 0, 0.005, 0.02, 0.1) and 38.3K; PW near the pulse's
  end (`pwf-*`; at 0.79 there is no pulse, `probe-pwf-0.79.txt`); VCO 2's pulse at MIDI 48 to 88 with R69
  20K, 19.8K and 19.6K, `narrow` at the comparator and `narrow_as_measured` read as the session's analysis
  reads it.
- `base-digests-df5a7d1.txt`: the SHA-256 of every section's netlist of the drawn and earlier builds at the
  base commit, as `the_drawing_and_the_earlier_builds_are_unchanged` pins them.
