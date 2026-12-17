# Evidence for the reference build `REFERENCE_2026_11_23`

Written by `crates/ms20-lab/examples/reference_2026_11_23_fit.rs` on the Linux workstation, ngspice 47 through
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

## Round 2 (`round2/`)

Written by `crates/ms20-lab/examples/reference_2026_11_23_round2_fit.rs` on the Linux workstation, ngspice 47 through
plugin-kit-spice's slots, 2026-11-23. See the report's part "Round 2".

- `fit-*.json`: the fits. They cover `fit-fm` (both pots, each alone), `fit-depth-{lp,hp}-{eg2,mg}`,
  `fit-pitch2`, `fit-cutoff-hp-rev2` and `fit-peak-rev2-{lp,hp}`. Each has its grid over the pot's
  electrical fraction and, per measured mark, the fitted fraction and the simulated value. The EG2 depth
  fits are the refits through R161. The FM MG grid was run with EG1's branch at rest (EG1 OUT 0 V), the
  later benches with it at full; FM EG1's depth is 0 in those runs, so its level doesn't enter.
- `verify-*.json`: every measured mark with the knob set by its dial mark through the committed tables:
  `verify ref LAW`, and `verify ref-rev2` for `cutoff-hp-rev2` and `peak-rev2-*`.
- `probe-eg-outputs.json`, `probe-fm-signs.jsonl`, `probe-filter-signs.jsonl`, `probe-eg2-filter.jsonl`:
  the drawn envelope paths, the key question's evidence.
- `limiter-*.json`: the PEAK limiter at PEAK 7, CUTOFF 6, REV 1 and REV 2.
- `hold-9.json`, `hold-10.json`: HOLD at marks 9 and 10 by the shared EG law.
- `pwm.json`: PWM IN as the proposal would carry it, VR9's top driven at 0 V and +1 V.

## The owner's answers (`owner/`)

Written by `crates/ms20-lab/examples/reference_2026_11_23_fit.rs` and `reference_2026_11_23_round2_fit.rs` on
Linux workstation, ngspice 47 through plugin-kit-spice's slots, 2026-11-24. See the report's part "Owner's answers".

- `fit-vca-ref.json`: the KLM-307 VCA on the reference build against the SUSTAIN marks.
- `probe-vca-large-ref.json`, `probe-vca-large-d87.json`: each VCA's 1 kHz gain at SUSTAIN 10 against the
  input's level (0.01 to 4 V peak), the KLM-307's (`ref`) and the early stage's (`d87`).
- `probe-level-voice.jsonl`: LEVEL through the joined voice (VCO 1's saw, the open filters, the VCA at
  SUSTAIN 10) at marks 10, 7, 5 and 1, with either VCA: the fundamental at the mixer, LP OUT and SIGNAL OUT.
- `probe-lp-vca-load.jsonl`: the low-pass's PEAK 10 pitch at CUTOFF 0, 1, 2 and 6 and its PEAK 7 peak at
  CUTOFF 6, with LP OUT open, loaded by the early VCA or by the KLM-307's, on the laws as they stood before
  the refit.
- `probe-eg-tracks.jsonl`: each EG time at mark 10 with its track set to the E96 values around the estimate.
- `verify-eg.json`: every mark of every EG time on the fitted tracks (`verify ref eg`).
- `probe-r169.jsonl`: EG2's sustain top, attack end and ATTACK 0's first peak with R169 from 3.9 to 4.3 kΩ.
- `fit-porta.json`: PORTAMENTO refitted with C6 270 nF.
- `probe-hold-cv.jsonl`: KBD CV around a key's release with C6 220 and 270 nF, PORTAMENTO 0 and 10.
- `fit-pitch2.json`, `verify-pitch2.json`: VCO 2 PITCH refitted and verified with R55 36 kΩ.
- `fit-cutoff-lp.json`, `fit-cutoff-lp-rev2.json`, `verify-cutoff-lp.json`, `verify-cutoff-lp-rev2.json`: both
  low-pass CUTOFF laws refitted and verified with LP OUT loaded by the KLM-307 VCA.
- `fit-depth-lp-eg2.json`, `fit-depth-lp-mg.json`, `probe-depth-refine.jsonl`, `verify-depth-lp-eg2.json`,
  `verify-depth-lp-mg.json`: the low-pass depth laws refitted on the loaded bench (two marks refined by one
  secant step each) and verified; `verify-depth-lp-*-before-refit.json` are the old laws on the loaded bench.
- `verify-peak-lp.json`: REV 1's low-pass PEAK on the loaded bench (not refitted).
- `fit-peak-rev2-lp.json`, `verify-peak-rev2-lp.json`: REV 2's low-pass PEAK refitted at the new CUTOFF 6.
- `probe-hp-peak-readings.jsonl`: REV 1's high-pass PEAK at marks 2, 6 and 8 under three readings, LP OUT open
  and loaded. `fit-peak-hp.json`, `verify-peak-hp.json`: REV 1's high-pass PEAK refitted on the loaded bench.
- `limiter-rev1-lp.json`, `limiter-rev1-hp.json`, `limiter-rev2-lp.json`: round 2's limiter check on the
  loaded bench with the refitted laws.
- `fit-fm.json`, `verify-fm-mg.json`, `verify-fm-eg1.json`: FM MG and FM EG1 refitted and verified with R55
  36 kΩ (the FM bench carries VCO 2).

## The high-pass PEAK reading (`hp-peak/`)

Written by `crates/ms20-lab/examples/reference_2026_11_23_fit.rs` and `reference_2026_11_23_round2_fit.rs` on
Linux workstation, ngspice 47 through plugin-kit-spice's slots, 2026-11-24, on the loaded bench (LP OUT loaded by the KLM-307
VCA at SUSTAIN 10). See the report's part "High-pass PEAK reading".

- `probe-hp-peak-offset-ref.json`, `probe-hp-peak-offset-ref-rev2.json`: each high-pass at CUTOFF 6 and PEAK 0 to 8
  by the laws as committed before the refit, under round 1's reading (`round1`), the consistent one (`consistent`,
  the bench's now), the main path (`main`, `lp_out` over the open `lp_out`), the high-pass over its own open take
  less a median to 40 kHz or 18 kHz, and the open low-pass's response, with the offset between the first two.
- `fit-peak-hp.json`, `fit-peak-rev2-hp.json`: both high-pass PEAK laws refitted on the consistent reading (REV 2's
  mark 6 at 11.56 dB re open).
- `verify-peak-hp.json`, `verify-peak-rev2-hp.json`: every mark through the committed tables.
- `verify-peak7.json`: round 1's cross-check at PEAK 7 and CUTOFF 2 to 8 with the refitted law (the high-pass's
  targets re open). `probe-peak7-old-law-consistent.jsonl`: the old law (PEAK 7 at 0.64109) at CUTOFF 2 and 4 on
  the consistent reading. `verify-peak7-rev2-hp.json`: the same cross-check for REV 2's high-pass at CUTOFF 0 to 10.
- `limiter-rev1-hp.json`, `limiter-rev2-hp.json`: round 2's limiter check at the refitted PEAK 7.
- `probe-hp-open-dial.jsonl`: the high-pass peak at PEAK 7 with the open take's high-pass at fraction 0 (the bench)
  or at the CUTOFF law's mark 0 (where the clone's open take had its dial), CUTOFF 0 to 6, both builds.

## The open take through the laws (`open-take/`)

Written by `crates/ms20-lab/examples/reference_2026_11_23_fit.rs` and `reference_2026_11_23_round2_fit.rs` on
Linux workstation, ngspice 47 through plugin-kit-spice's slots, 2026-11-24, on the loaded bench with the open take and the
unmeasured filter at the CUTOFF laws' marks 0 (high-pass) and 10 (low-pass). See the report's part "Open take through
the laws".

- `verify-cutoff-lp.json`, `verify-cutoff-hp.json`, `verify-cutoff-lp-rev2.json`, `verify-cutoff-hp-rev2.json`: the
  four CUTOFF laws re-verified.
- `verify-peak-lp.json`, `verify-peak-hp.json`, `verify-peak-rev2-lp.json`: three PEAK laws re-verified (not refitted).
- `verify-peak-rev2-hp-before-refit.json`: REV 2's high-pass PEAK on the new benches before its refit;
  `fit-peak-rev2-hp.json`, `verify-peak-rev2-hp.json`: refitted and verified.
- `verify-peak7.json`: REV 1's PEAK 7 cross-check at CUTOFF 2 to 8. `verify-peak7-rev2-hp.json` (refitted law) and
  `verify-peak7-rev2-hp-before-refit.json`: REV 2's high-pass at CUTOFF 0 to 10.
- `verify-depth-lp-eg2.json`, `verify-depth-lp-mg.json`, `verify-depth-hp-eg2.json`, `verify-depth-hp-mg.json`: the
  four depth laws re-verified.
- `limiter-rev1-lp.json`, `limiter-rev1-hp.json`, `limiter-rev2-lp.json`, `limiter-rev2-hp.json`: round 2's limiter
  check at PEAK 7 and CUTOFF 6.

## PWM IN (`pwm-in/`)

The same examples and machine, 2026-11-24, on `REFERENCE_2026_11_23` with VCO 1's PWM IN jack (R10 402 kΩ). See the
report's part "PWM IN".

- `fit-pw.json`: the static PW law refitted to the new normal (marks 0 to 8).
- `probe-pw-closing.json`: the PW fraction where the static pulse closes (`probe-pw-closing`).
- `verify-pw.json`: the static law through the dial, marks 0 to 10.
- `verify-pwm.json`: PWM IN's depth (least-squares slope over each mark's measured span), the high share at 0 V, and
  the closing volts at PW 6, 8 and 10 on each side.
