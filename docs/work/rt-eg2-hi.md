# Worker brief: EG2's HI model, against its CPU slice and ngspice

Written 2026-11-08 by the lead for one worker. Read the shared-machine rules, `docs/brief-realtime.md`
(the stage's frozen brief), the last records of `docs/decisions.md` (D99 to D108; D99 is EG2's
CMOS cure) and `docs/realtime/cost.md` ("Option 1": EG2's edges) first. Then the CA-72, the gold
standard (`~/Code/ca-72`, read with `git show github/main:<path>`): `docs/circuit/numerics.md`
("Real-time keyboard circuit", "Potato", "High Fidelity", "Performance") and its contour code
under `crates/ca72`. Read EG2's transcription in `docs/circuit/eg2.md`.

## The task and why

HI, the shipping quality, is built as the CA-72's was: a real-time model per block, held to
ngspice (D108). Its whole voice must cost about 2.7 to 3.7 us a 48 kHz sample. EG2 is CMOS
switching (IC22, IC23, the hold latch) around RC timing; the device-level engine takes 18.6 us a
sample and a 63 ms worst block for it (D106). This task finds out whether a faithful HI model of
EG2 fits **0.15 us a 48 kHz sample**, the lead's slice, with no block slower than the brief's
worst-block budget allows.

1. **The model**, in the crate `ms20` (`src/hi/eg2.rs` or as you judge), with no ngspice
   dependency: EG2 as its circuit behaves (the gate and retrigger logic, the hold latch, each
   segment's RC network with the CMOS switches' on-resistances and thresholds as they shape the
   segment and its transitions), exact where the network is linear between switching events,
   with the events located within a sample; HOLD, ATTACK, DECAY, SUSTAIN and RELEASE and the
   trims read from `ms20-circuit` as data. Any iterative solve counts its stops at its cap.
2. **Against ngspice**, on the lab's EG2 benches as `examples/eg2_notes.rs` and
   `scripts/realtime/compare_eg2.py` use them (the diagnostic pattern `scripts/calibration/reference-2026-11-06/jobs/eg2-diag.txt`,
   and each control at its ends and middle): `eg2_vca` and `eg2_reverse` within the brief's
   figures (1 mV, times within 0.1 %), the retriggers and short notes included; record each
   figure as found with a ceiling a little above it in a test. Note ngspice's own maximum step
   on the bench where it limits what an edge comparison can show.
3. **The cost**, in release with `debug = 1`, paced at 256 frames and 48 kHz, under the timing
   lock held exclusively with `uptime` before and after (wait for it; never break it): the mean
   per sample and the worst block, including blocks with gate edges and fast retriggers.
4. **The table** in `docs/realtime/cost.md` (a new section, "HI: EG2") and its figures in
   `docs/realtime/fidelity.md` (another worker may create it; add your own section).

If the slice cannot be met faithfully, stop and say by how much and what would change it; that
is the owner's decision (the brief).

## Branch and machine

Your own checkout, on a new branch from the real-time stage:
`git switch -c w/rt-eg2-hi origin/w/realtime` (fetch first). Your own `CARGO_TARGET_DIR`
(`~/.cache/ms20-target-rt-eg2-hi`). Linux workstation; check `nice` first; builds and simulations at nice 19
under `ionice -c3`, `CARGO_BUILD_JOBS=4`; ngspice only through the lab's runner. Another worker
(the filters) works beside you.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/brief-realtime.md`, `docs/circuit/assumptions.md`
(the lead's), any part value, trim or device card, the reference's netlists, plugin-kit (if it
needs a change, say so in the report), `main`, any other branch, any remote, other repositories,
the machine's settings, other users' processes. No push, no merge, no download. Open no audio
device.

## Done when

- The model runs EG2, its fidelity tabulated against ngspice with tests holding each figure, its
  cost measured paced under the lock; or the stop above with its figures.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test --workspace` in debug pass.
- `docs/work/rt-eg2-hi-report.md`: at most 40 lines of plain prose, with the evidence and the
  commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit and write the report. Never answer a failure by loosening a
tolerance or voicing by ear.
