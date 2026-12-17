# Worker brief: the council's fixes to the circuit reference

Written 2026-11-09 by the lead. Read the shared-machine rules, `docs/brief.md`, the last records of
`docs/decisions.md` (D14, D35, D38, D49, D54, D86 to D99, D118, D121, D122) and
`docs/circuit/assumptions.md` first.

## The task

An independent review (D121) found these; fix each, with a test that would have caught it:

1. **The block chain drops loads silently.** `selected()` in `crates/ms20-lab/src/block_chain.rs`
   keeps only the designators that exist in the chosen build, so the KLM-307 filters and the later
   VCA lose their downstream loads (R100, R104, R96, R91, R76, R78, R79, R123, R121, R125, R122 and
   the IC12 sections have no counterpart there). Make it fail when a requested part is missing,
   then give each build its own loads, read from `klm307.rs` and the later VCA's section (the
   drawn passive networks at each cut, as `docs/circuit/block-chain.md` defines a cut). A test
   builds every cut for both filter builds and both VCAs and checks that each load is present and
   connected. Record the cuts in `docs/circuit/block-chain.md`.
2. **D99's CD4007 junction charge** cites the MC14007's 5 pF input capacitance, which is a gate
   with its protection, not the pads' diffusion junctions. Keep the value (it is what makes the
   EG2 fixture converge) but relabel it everywhere as an assumption: the card's comment in
   `devices.rs`, `components.md`, and a new numbered assumption replacing A30's stale zero. Say
   in it what would settle it (terminal capacitance at the EG2 operating voltages) and that the
   NMOS-only pins 5 and 9 have a junction to VSS in the sheet's topology, with the VDD diode a
   modelling choice. You may edit `assumptions.md` for A6 and A30 only (A6 still says the
   2SC1623 and 2SA812 sheets are not cached; D48 and D49 cached them).
3. **Control laws in dial conversion** (`crates/ms20-lab/src/patches.rs`): the ESP's VR5 and VR6
   are C taper on the drawing and are converted linearly; `HpMg` and `Volume` take the audio law
   whatever the build, though the KLM-307's high-pass MG pot and the later VCA's volume are B.
   Represent a C law (stated as an assumption: its curve from the era's convention, with its
   source), and choose each control's law from the build's typed taper. Tests for both builds.
4. **The Korg35 reverse-beta regression** (`crates/ms20-lab/tests/devices.rs`) biases the
   emitter-base junction 5.6 V in reverse, past both sheets' 5 V rating. Move it inside the
   rating and keep it labelled as an assumption regression, not a qualification.
5. **VCO 2's pulse, by simulation only, no default changed.** The drawn divider (R70 100k, R69
   22k) puts the threshold 2.705 V, about 54 mV under the simulated saw's peak, and the pulse comes
   out about 31 dB under VCO 1's saw (D89). Measure the saw's peak, the margin and the pulse level
   for each of: as now; the reset transistors' cards (2SC1685 S, 2SA564 S) rebuilt from their
   cached sheets (`2SC1685Q.pdf`, `2SA564-original.pdf`) as named variants; the timing capacitor's
   10 ohm resistance (A15) at 0; and the tighter tolerances the VCO work needed (CHGTOL 1e-18,
   TRTOL 1, D118); then the combination. Report a table. If the pulse appears, say which change
   makes it; the lead and the owner decide what follows.
6. **Draft the measurement list** for next week's recording session on the clone,
   `docs/work/clone-session-3-plan.md`, from D121's open questions that a clone can answer: VCO 2's
   saw peak-to-peak and the voltage at the R70/R69 junction (or its equivalent) at two pitches,
   and its pulse width; each EG2 control measured separately across its dial; the filter cutoff
   in volts or hertz per CUTOFF mark for both filter types; the VCA's gain against EG2's voltage.
   For each: what to measure, where, how, and which decision it settles. Keep it short.

## Branch and rules

Your own checkout, on a new branch: `git fetch origin && git switch -c w/council-fixes
origin/w/realtime` (it carries `main`). Your own `CARGO_TARGET_DIR`
(`~/.cache/ms20-target-council-fixes`); nice 19 under `ionice -c3`, `CARGO_BUILD_JOBS=4`; ngspice
only through the lab's runner; `TMPDIR` under `~/.cache` if `/tmp` is short. Don't touch
`docs/decisions.md`, `docs/work/STATUS.md`, `docs/brief*.md`, any drawn part value or default
build or trim, the real-time crate `ms20`, `main`, other branches or remotes. No push, merge or
download. Done when items 1 to 6 are done, fmt, clippy and `REQUIRE_NGSPICE=1 cargo test
--workspace --no-fail-fast` in debug pass (load-gated refusals said), and
`docs/work/council-fixes-report.md` (at most 40 lines) lists each fix, its test and the commits.
Commit after each item; do not end your turn while a run you need is still going; if ngspice
slots are not free within about 30 minutes, record that and go on.
