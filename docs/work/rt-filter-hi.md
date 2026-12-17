# Worker brief: the REV 1 filters' HI model, against its CPU slice and ngspice

Written 2026-11-08 by the lead for one worker. Read the shared-machine rules, `docs/brief-realtime.md`
(the stage's frozen brief), the last records of `docs/decisions.md` (D100 to D108) and
`docs/realtime/cost.md` first. Then the CA-72, the gold standard (`~/Code/ca-72`, read with
`git show github/main:<path>`): `docs/circuit/numerics.md` ("Real-time filter", "Potato",
"Performance") and its filter's code under `crates/ca72`. Read the transcription of the filters
in this repository's `docs/circuit/hp.md`, `lp.md` and `vca.md`.

## The task and why

HI, the shipping quality, is built as the CA-72's was: a real-time model per block, held to
ngspice (D108). Its whole voice must cost about 13 to 18 % of a core on the Linux workstation at 48 kHz and
256 frames, about 2.7 to 3.7 us a sample. The costliest path is the Korg35 filters with their
PEAK limiters; the device-level engine takes 30 us a sample for them (D106). This task finds out
whether a faithful HI model of them fits **1.2 us a 48 kHz sample**, the lead's slice for the
filters and the VCA.

**The path:** FILTER TYPE REV 1 at the default build (`Build::REFERENCE_2026_11_06`,
`Trims::REFERENCE_2026_11_06`, D87, D89, D90): the high-pass Korg35 with its PEAK limiter, the
low-pass Korg35 with its, the VCA (`circuit::Vca` at its default, D97), their CUTOFF, PEAK, and
EG2 and MG depths as inputs at control rate.

1. **The model**, in the crate `ms20` (`src/hi/filter.rs` or as you judge), with no ngspice
   dependency: the linear networks as their exact discrete-time equivalents; the Korg35 cores
   and the limiters as small nonlinear state-space solves at the rate they need (oversampled
   where the nonlinearity needs it, as the CA-72's filter runs at four times, through the kit's
   resampling if it has one, otherwise reported); every part value, trim and law read from
   `ms20-circuit` as data. Iterative solves count the times they stop at their caps; analytic
   Jacobians are checked against central differences in a test.
2. **Against ngspice**, on the lab's own filter benches (`ms20-lab`'s `filters::deck_with`, the
   takes' drive as `filter_drive` and `scripts/realtime/compare_drive.py` use it): harmonics 1
   to 20 at the takes' drive; the resonance's frequency and level at CUTOFF marks 0, 2, 4, 6, 8,
   10 and PEAK 0, 7, 10, small signal; self-oscillation pitch where PEAK makes it; the VCA's
   gain law. Aim at the brief's Reference figures (resonance within 0.5 cent and 0.5 dB,
   harmonics within 0.05 dB, self-oscillation within 1 cent); record each figure as found, with
   a ceiling a little above it in a test, so a regression fails.
3. **The cost**, in release with `debug = 1`, one voice on one thread, paced at 256 frames and
   48 kHz, under the timing lock held exclusively with `uptime` before and after (wait for the
   lock; never break it): the mean per sample and the worst block, at the default panel and at
   the costliest settings you find (PEAK 10 with high CUTOFF, the takes' hottest drive).
4. **The table** in `docs/realtime/cost.md` (a new section, "HI: the REV 1 filters") and the
   figures in `docs/realtime/fidelity.md` (create it): each measure, its figure, its ceiling.

If the slice cannot be met faithfully, stop and say by how much and what would change it; that
is the owner's decision (the brief).

## Branch and machine

Your own checkout, on a new branch from the real-time stage:
`git switch -c w/rt-filter-hi origin/w/realtime` (fetch first). Your own `CARGO_TARGET_DIR`
(`~/.cache/ms20-target-rt-filter-hi`). Linux workstation; check `nice` first; builds and simulations at
nice 19 under `ionice -c3`, `CARGO_BUILD_JOBS=4`; ngspice only through the lab's runner. Another
worker (EG2) works beside you.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/brief-realtime.md`, `docs/circuit/assumptions.md`
(the lead's), any part value, trim or device card, the reference's netlists, plugin-kit (if it
needs a change, say so in the report), `main`, any other branch, any remote, other repositories,
the machine's settings, other users' processes. No push, no merge, no download. Open no audio
device.

## Done when

- The model runs the path, its fidelity tabulated against ngspice with tests holding each figure,
  its cost measured paced under the lock; or the stop above with its figures.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test --workspace` in debug pass.
- `docs/work/rt-filter-hi-report.md`: at most 40 lines of plain prose, with the evidence and the
  commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit and write the report. Never answer a failure by loosening a
tolerance or voicing by ear.
