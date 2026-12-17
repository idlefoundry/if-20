# Worker brief: EG2's switching events as logic

Written 2026-11-08 by the lead. Read the shared-machine rules, `docs/brief-realtime.md` (the stage's frozen
brief), the last records of `docs/decisions.md` (D99, D108 to D110), and on `w/rt-eg2-hi`:
`docs/work/rt-eg2-hi-report.md` (three rounds), `docs/realtime/eg2-hi.md`, the EG2 sections of
`docs/realtime/cost.md` and `fidelity.md`, `crates/ms20/src/hi/eg2.rs` and its tests. Read EG2's
transcription in `docs/circuit/eg2.md`. Then the CA-72 (`~/Code/ca-72`, `git show github/main:`):
how its keyboard circuit's logic and contours are modelled (`docs/circuit/numerics.md`).

## The task and why

EG2's contour model fits (0.052 to 0.079 us a sample, within 0.987 mV of ngspice; D110) and is
kept. Its switching events do not yet: modelled as closed-form affine cells, the hold latch's
regeneration chattered through 1,164 events in one block (9.6 ms), and the voltage between events
missed by 4 mV. In the circuit, the latch snaps once; a note has a handful of events.

1. **The events as logic:** each CMOS gate (IC22, IC23) a switch that changes state when its input
   crosses its threshold, taken from the CD4007 card's transfer; the hold latch's regeneration
   instantaneous, with whatever hysteresis its loop gives; Q22 and C43's pulse memory and Q21 and
   C41's comparator as their RC nodes in closed form between events, each crossing time found from
   the closed form (a bracketed root, counted and capped); the accepted contour model restarted at
   each event, as now. A note has a bounded number of events, and a test enforces a ceiling on
   events per edge. Write the derivation in `docs/realtime/eg2-hi.md` (a new section): each
   simplification, why it is safe, and its measured effect.
2. **Against ngspice:** the existing 1 us edge bench (D110): every event within one 48 kHz sample;
   `eg2_vca` and `eg2_reverse` within 1 mV between events, with segment starts aligned and each
   event's offset gated separately, and the absolute-axis difference reported. Then the control
   matrix (HOLD, ATTACK, DECAY, SUSTAIN and RELEASE at ends and middle, fast retriggers, short
   notes). If the voltage miss persists, find which part of the model causes it before anything
   else (the contour's coupling to the events, the thresholds, or the sustain divider), and say.
3. **The cost:** the complete EG2 at or under 0.15 us a sample (up to 0.2 acceptable), the worst
   block within the brief's limit, paced under the exclusive lock with uptime before and after.

If it cannot be met faithfully, stop and report the figures; EG2's events then go to the owner.

## Branch and machine

Your own checkout, on a new branch from the third round: `git fetch origin && git switch -c
w/rt-eg2-hi-2 origin/w/rt-eg2-hi`. Your own `CARGO_TARGET_DIR` (`~/.cache/ms20-target-rt-eg2-hi-2`).
Linux workstation, at nice 19 under `ionice -c3`, `CARGO_BUILD_JOBS=4`; ngspice only through the lab's
runner. Another worker (the filters) works beside you.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md`, `docs/brief-realtime.md`, `docs/circuit/assumptions.md`
(the lead's), any part value, trim or device card, the reference's netlists, plugin-kit, `main`,
any other branch, any remote, other repositories, the machine's settings, other users'
processes. No push, no merge, no download. Open no audio device.

## Done when

- EG2 complete (contour and events) with its fidelity guarded by tests and its cost measured; or
  the stop above.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` in debug pass (a load-gated test may
  refuse at a load of 24 or more; say so).
- `docs/work/rt-eg2-hi-2-report.md`: at most 40 lines of plain prose, with the commits.

Commit as you go; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit and write the report. Never answer a failure by loosening a
tolerance or voicing by ear.
