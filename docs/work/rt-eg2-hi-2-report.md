# Report: EG2's switching events as logic (rt-eg2-hi-2)

Branch `w/rt-eg2-hi-2`, from `w/rt-eg2-hi` at 78bc940; omarchy only. EG2 is complete at HI in
`crates/ms20/src/hi/eg2_events.rs`: the accepted contour, restarted at every gate change, and its
events. It meets fidelity on every matrix case but misses the cost on one case and the one-sample
event gate on five slow cases. Nothing was changed in any part, trim, card or reference netlist.

The earlier 4 mV miss had two causes. IC23.e's unbuffered output rises over about 60 us at the
attack's end while C41 decays through it. Q21's collector-base charge (its Miller feedback) delays
that by about 13 us. A logic step at ngspice's own crossing times still misses by 14 to 24 mV at
the fastest ATTACK. So the events are logic where the circuit switches fast:
- Q22 at its threshold, along a prepared edge.
- The hold latch at its folds, with prepared delays and output tails.
- C43 and C42 located from prepared time coordinates; Newton roots, counted and capped.

Around the attack's start and end, a bounded window integrates C41, Q21 and IC23.e's input. This
departs from the brief's closed form for Q21; the measured reasons are in `eg2-hi.md`, "Events as
logic". Measured effects: the attack gate as a switch, 150 us and 84 mV; Q21 without junction
charge, 19 us and 12 mV; no latch fold delay, 30 us; Q22 at its DC threshold, 5.2 us.

Against fresh ngspice (`fidelity.md`), the 1 us edge bench has all 12 events within 1.40 us,
`eg2_vca` within 0.388 mV and `eg2_reverse` within 0.362 mV between aligned segments; unaligned,
1.34 and 1.59 mV. Over the sixteen-case control matrix every segment is within 0.773 mV. Every
event is within one sample (3.41 us at most) except at HOLD 0.5 and 1, ATTACK 0.5 and 1 and all
0.5. There the slow crossings land 37 to 291 us off (at most 18 parts per million of elapsed
time). That misses the event gate but is below the contour's own accuracy at those slopes.
References use a one-sample maximum step: at the original 100 us, interpolating the reference
alone moved C40 by up to 3 mV where RELEASE 0 discharges it.

Paced cost under the exclusive lock (`cost.md`): median means of 0.153 to 0.202 us a sample for
the four ordinary control sets and 0.082 idle, but **0.239 for fast retriggers** (over 0.2). Worst
blocks are 175 to 1,507 us, within the 1.813 ms whole-voice limit. B's attack start uses 83 % of
it, a concern for the voice. No timed block allocated and no solve capped. A second series,
disturbed by other work (load 16), was discarded and recorded.

Checks in debug: `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D
warnings` pass; the `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` result follows.

Proposals for the lead: accept the contour and events as EG2's HI model with the recorded
slow-crossing shortfall. Take the fast-retrigger cost (0.239) and B's worst block to the owner,
or allow one more bounded pass on per-edge work. Record that EG2 references need a one-sample
maximum step.

Commits: e92f967, 1d71821, 59c1539, 7a269c9, c15ffd5, bbc61cc; the records and this report are
committed separately. No audio was rendered; the listening page was not changed.

For the circuit-plugin skill: compare a host-rate model with its reference at the model's
samples. Interpolating the model across a fast step manufactures error. Give the reference a
maximum step no longer than a host sample before a 1 mV gate.
