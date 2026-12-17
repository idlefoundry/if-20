# Report: EG2's switching events as logic (rt-eg2-hi-2)

Branch `w/rt-eg2-hi-2`, from `w/rt-eg2-hi` at 78bc940, on the Linux workstation. EG2 is complete at HI in
`crates/ms20/src/hi/eg2_events.rs`: the accepted contour, restarted at every gate change, and its
events. It meets fidelity on every case but misses the cost on one and the one-sample event gate on
five slow ones. No part, trim, card or reference netlist was changed; no audio was rendered.

The earlier 4 mV miss had two causes. IC23.e's unbuffered output rises over about 60 us at the
attack's end as C41 decays through it, and Q21's collector-base charge delays that by about 13 us. A
logic step at ngspice's own crossing times still misses by 14 to 24 mV at the fastest ATTACK. So the
events are logic where the circuit switches fast: Q22 at its threshold along a prepared edge, the
hold latch at its folds with prepared delays and output tails, C43 and C42 located from prepared
time coordinates (Newton roots, counted and capped). Around the attack's start and end a bounded
window integrates C41, Q21 and IC23.e's input. This departs from the brief's closed form for Q21,
for measured reasons (`eg2-hi.md`, "Events as logic"): the attack gate as a switch misses by 150 us
and 84 mV; Q21 without junction charge by 19 us and 12 mV; no latch fold delay, 30 us; Q22 at its DC
threshold, 5.2 us.

Against fresh ngspice (`fidelity.md`), the 1 us edge bench has all 12 events within 1.40 us,
`eg2_vca` within 0.388 mV and `eg2_reverse` within 0.362 mV between aligned segments (unaligned,
1.34 and 1.59 mV). Over the sixteen-case control matrix every segment is within 0.773 mV. Every
event is within 3.41 us except at HOLD 0.5 and 1, ATTACK 0.5 and 1 and all 0.5, whose slow
crossings land 37 to 291 us off: at most 18 parts per million of elapsed time and below the
contour's own accuracy, but over one sample. References use a one-sample maximum step; at the
original 100 us, interpolating the reference alone moved C40 by up to 3 mV at RELEASE 0.

Paced cost under the exclusive lock (`cost.md`): median means of 0.153 to 0.202 us a sample for the
four ordinary control sets and 0.082 idle, but 0.239 for fast retriggers, over the 0.2 allowance.
Worst blocks are 175 to 1,507 us, within the 1.813 ms whole-voice limit; B's attack start uses 83 %
of it. No timed block allocated or capped. A series disturbed by load 16 was discarded and recorded.
Checks in debug: `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D
warnings` pass; `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` passed 204, ignored the
existing calibration test, and had one load-gated refusal (block_chain's native round trip, load
over 24 from other work), which passed alone at load 16.6 to 20.
Proposals for the lead: accept the contour and events as EG2's HI model with the recorded
slow-crossing shortfall. Take the fast-retrigger cost and B's worst block to the owner, or allow one
more bounded pass on per-edge work. Record that EG2 references need a one-sample maximum step.
Commits: e92f967, 1d71821, 59c1539, 7a269c9, c15ffd5, bbc61cc, 758744c; this report separately.
For the circuit-plugin skill: compare a host-rate model at its own samples, and give the reference
a step no longer than a host sample before a 1 mV gate.
