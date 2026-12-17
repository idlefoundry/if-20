# Provenance of the EG2 CMOS review

Reviewer: independent, fresh context, at parent `f973f39`, on the Linux workstation,
2026-11-05. No simulator, build, test run, download or installation. Rendering and log
reads ran at nice 19 under `ionice -c3`. Renders and crops went to a scratch directory
outside the repository and are not re-hosted; coordinates below regenerate them.

## Source hashes, rehashed against `docs/circuit/sources/manifest.tsv`

All match the manifest.

| File in `~/.cache/ms20-sources` | SHA-256 |
|---|---|
| `Korg_MS-20_Service_Manual.pdf` | `4f6487d0faabe0e1bb3715e81150f63486d84be6aabd8406a8102e6466242fdb` |
| `Korg_MS-20_Service_Manual-alt.pdf` (hashed only; not needed for legibility) | `2906a367f2827a8a2c32a08db44923e50bf9bf561e9eaeb132639b3a0541a81e` |
| `cd4007ub.pdf` | `0fa7a22b4643e9f19f6eaaf772f03307a552465f1beed0c8f10aa0ce9df706d6` |
| `cd4069ub.pdf` | `daa9e62c039a9539731221922e552d67311ddce7d144c9bd3f556e9e97862eac` |
| `ngspice-source/ngspice-47.tar.gz` | `894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f` |

The unpacked ngspice files cited (`mos1/mos1load.c`, `mos1/mos1set.c`, `dio/dioload.c`,
`devices/cktinit.c`) match the original-file hashes in
`docs/work/solver-observation-evidence/baseline-build.json`.

The retained D67 trace `~/.cache/ms20-solver-observation/logging/one-run/ngspice.log`
(`13eb6f87…c5500cf`) and `observation.json` (`8c7ce013…f09e028a`) match the hashes
recorded in the committed `observation.json`. Also read: `baseline/one-run/circuit.cir`
(`cce198e7…6626a`) and `logging/one-run/plot0.raw` (`8f0fc3e9…4105`).

## Crops (pdftoppm, width x height +x +y)

Service PDF page 4 at 300 dpi: 1000 x 780 +300 +1980; 1000 x 650 +300 +2680;
480 x 400 +520 +2230 (IC22, enlarged twice); 420 x 300 +380 +2480 (sustain);
380 x 320 +380 +2240 (pins 1, 2 and 13); 480 x 260 +780 +2780 (hold chain);
1000 x 750 +1100 +2400. Page 4 at 600 dpi: 1200 x 1040 +1560 +4760 (gate 6 and
gate 3 routing). Page 11 at 300 dpi, whole page reduced by three (parts list).
`cd4007ub.pdf` pages 1 and 2 at 450 dpi: functional diagram 690 x 735 +2655 +525;
figure 1 at 960 x 780 +390 +2820, 990 x 780 +1320 +2820, 990 x 360 +690 +3645.
`cd4069ub.pdf` pages 8, 9 and 15 at 110 to 130 dpi (figures 1 to 10 and 21).

## Repository material read

the shared-machine rules, `docs/brief.md`, D66 to D69 of `docs/decisions.md`, `docs/work/eg2-cmos-review.md`,
`docs/circuit/eg2.md`, `components.md` lines 164 to 195, `assumptions.md` A23 and A26,
`review-transcription.md` (T13 and the index), `review/transcription-r2-filters-vca-eg.md`
sections on EG2, the parts list and unclear readings, the IC19 row of `eg1.md`,
`crates/ms20-circuit/src/circuit/eg2.rs`, `devices.rs` lines 417 to 461,
`crates/ms20-lab/src/models.rs` lines 123 to 214, `crates/ms20-lab/tests/devices.rs`
lines 1090 to 1233, `crates/ms20-lab/tests/filters_tables.rs` lines 92 and 262 to 290,
`docs/work/solver-observation-report.md` and its evidence `interpretation.md`,
`observation.json` (structure and selected contexts) and `trace-excerpts.log`.

## Not inspected

`logging.patch` beyond its file size; the other solver-observation evidence files; the
alternate scan's pixels; other blocks' transcriptions; `cd4011b.pdf`; any Motorola
MC14007 or MC14069B sheet (none is cached); the complete derived history beyond its
node-convergence records; the baseline trace; the archive repository.

## Analysis record

`extract_eg2_iterates.py` decoded every node-convergence record of the retained trace
(1,776; 1,505 in EG2). `eg2-node-iterates-after-560us.tsv`
(`c35aa836…dd75c31b`) holds the EG2 records after 560 us other than `eg2_shared`, and the
first 24 `eg2_shared` ones. They are Newton iterates of attempts, not accepted states.
