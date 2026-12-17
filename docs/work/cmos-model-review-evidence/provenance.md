# Provenance

Machine Linux workstation (session nice 0; all rendering, qpdf and Python ran at nice 19, rendering
and the constraint run also under ionice -c3). Parent 74aeb60. Tools: pdftoppm and pdftotext
26.08.0 (poppler), qpdf 12.4.1, Python 3.14.7 standard library only. No ngspice, Cargo,
download, audio or listening-page action. Scratch renders and qpdf output stayed in
/tmp/cmos-review-renders and /tmp/cmos-review-work, outside git; no source image is retained.

## Sources (rehashed against docs/circuit/sources/manifest.tsv; all four match)

| File in ~/.cache/ms20-sources | SHA-256 | Pages read whole |
|---|---|---|
| mc14007ub-onsemi.pdf | 4686f00a31b70df123a652128b87be8c498ffccb9868756a80e07cad9c779bf5 | 1 to 5 (rendered 110 dpi; 3 and 4 at 170, figures 3/4 at 300) |
| mc14069ub-onsemi.pdf | cb55d2717aeb536997d5debb780fb6fc15851d992bc1ba403a662d6f17421a5b | 1 to 3 (3 at 170 dpi); 4 to 6 by text |
| cd4007ub.pdf | 0fa7a22b4643e9f19f6eaaf772f03307a552465f1beed0c8f10aa0ce9df706d6 | 1, 2 (120 dpi) |
| cd4069ub.pdf | daa9e62c039a9539731221922e552d67311ddce7d144c9bd3f556e9e97862eac | 8 (120 dpi); table text 4 to 5 |

ngspice 47 source: archive 894e6496...675f matches `solver-observation-evidence/baseline-build.json`;
`mos1load.c`, `mos1set.c`, `mos1temp.c`, `mos1defs.h`, `dioload.c` and `cktinit.c` rehash equal
to that file's original-file hashes. Read, never built.

## Derivation chain

1. `qpdf --qdf --object-streams=disable mc14007ub-onsemi.pdf m7.qdf.pdf`
   (output SHA-256 b1715142890ecacf782fad065debc60726610de32d6eb2fdd0f355f1d9f49e1b).
2. `python3 -I pdf_paths.py m7.qdf.pdf 4 > p4paths.json`
   (61470bcbf5b5f163e0fd69afc62705d9274bca36569fc73fc5ec08bd87991300; rerun byte-identical).
   Page 4's figures are vector polylines; axes come from the drawn grid (figure 4: 0 to 10 V at
   x 339.70 to 545.16, 0 to 20 mA at y 178.58 to 322.64; figure 3: -10 to 0 V at x 89.57 to
   295.03, -20 to 0 mA at the same y). Curves are identified by the drawn label-arrow tips.
3. `python3 -I fig34_curves.py p4paths.json > fig34-curves.json`. Both arrows reaching the two
   coincident source curves (path 283 and the first half of path 289) are flagged ambiguous;
   both values are reported, neither chosen.
4. `python3 -I offline_constraints.py fig34-curves.json > constraints.json` (lead bound, MOS1
   RS/RD families on a 0.02 V by 1 ohm grid at lambda 0.01, transfer feasibility over all N/P
   member pairs, switching intercepts, dynamic-current capacitance, figure/table ratios).
5. `python3 -E -s test_offline.py` (log in test-offline.log): 9 tests pass. Two witnesses
   reproduce retained native D74 values (candidate drive within 1e-4 relative; baseline
   transfer within 2 mV); the rest reject NaN, infinities, non-numeric operands, short `cm`
   operands, unbalanced graphics state, nonpositive targets and missing curves.

## Repository inputs read (SHA-256)

| File | SHA-256 |
|---|---|
| crates/ms20-lab/src/models.rs | ff1d9a6965c87cb60ee89176d093f4dcfca5fe283aace5764e0851f0bf491882 |
| crates/ms20-circuit/src/devices.rs | e287d16edf2ca4d108e56622d44b485ecbfb3a17c600b9047570d86b61e651a0 |
| docs/work/cmos-qualification-protocol.md | a1a20a356b06c9c7247bef85f01a729f58569969e877f42c99df553721b0729a |
| docs/work/cmos-qualification-lead-review.md | 942096038a8012a169ba058190d4172d0390e33233fdd8ebf362409d528a41fe |
| docs/work/cmos-qualification-evidence/baseline.json | a02de0320554f18b8eb3dd0f8b77d51f11de6f5972a1d7acebe2c58746d425b0 |
| docs/work/cmos-qualification-evidence/candidate1.json | 8cc8de901a9845cf055543cacf7e81f4235afe0d5b46dc7234d04834c98e7e5c |

Also read: brief.md, decisions D68 to D76, cmos-qualification.md, its report and candidate1
record, source-note-correction.md, eg2-cmos-review-evidence/findings.md and lead-addendum.md,
eg2-node-qualification-report.md and its fixture.json, circuit/eg2.rs 160-180.
