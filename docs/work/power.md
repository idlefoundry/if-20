# Worker brief: the transcription's typed shape, and the power supply as a block of its own

Written 2026-10-06 by the lead for one Codex worker. Read `AGENTS.md` and `docs/brief.md` first;
they hold the project's rules, and this brief adds to them.

## The task and why

The brief wants the transcription as typed data in `crates/ms20-circuit`, generating the
netlists and the parts tables, and the power supply transcribed and checked as a block of its
own, never inside the voice. Nothing of the typed shape exists yet. You set it up, and the
supply is its first section, because no other worker touches it: another worker is getting the
whole voice through ngspice in `crates/ms20-lab/src/blocks/` (the archive's builders, ported),
and those blocks move into the typed shape afterwards, section by section, on your foundation.

1. **The typed shape, copied from the TR-808** (`~/Code/808-circuit`): `crates/tr808-circuit/
   src/part.rs` (the `Part`, its `Kind`, the `Parts` builder, `Section`, `Board`, `Taper`, the
   unit constants), `src/panel.rs` (the panel's controls and the trimmers), `src/circuit/mod.rs`
   (the sections and how a netlist's parts are gathered), and in the lab `src/netlist.rs` (the
   netlist written from the parts) and the parts-table command (`tr808-lab parts`). Adapt it to
   the MS-20:
   - `Board`: KLM-127 OLD PRODUCTION, KLM-128, KLM-129, and the Korg35 (Mori's drawing, its
     own designators inside each chip instance).
   - `Section`: every block the brief and `docs/circuit/manifest.md` name (keyboard, VCO1, VCO2,
     ring modulator, waveform selectors and mixer, high-pass filter, low-pass filter, VCA and
     output, EG1, EG2, modulation generator, wheel and total modulation, noise,
     sample-and-hold, modulation VCA, external signal processor, power supply), with only the
     supply filled in by you.
   - The device types come from `crates/ms20-circuit/src/devices.rs` (merged from the device
     models' branch) and their cards from `crates/ms20-lab/src/models.rs`.
   - `docs/circuit/conventions.md`, as the TR-808's: how drawings are cited (the service PDF's
     page and printed page, a crop's pixels), node names, global nets (`@vp` +15 V, `@vn`
     -15 V, `@raw` +18 V, `0`), and never a subcircuit port named `gnd`.
2. **The power supply section** (`src/circuit/power.rs`) from KLM-127 OLD PRODUCTION (service
   PDF page 4): every part with its designator, value and nodes, from the drawing read in crops
   (at most about 1000 x 800 pixels), the archive's `docs/ms20/transcription.md` (its supply
   section) and builder (`crates/daw-ms20-lab/src/power.rs`) as a second reading, and the
   parts list (PDF page 11) for the classes it lists. The open readings stay open and visible:
   C23 is 1000 uF on the drawing and 10000 uF in the parts list (`docs/circuit/carryover.md`,
   question 3): transcribe the drawing's value and keep the list's as a named alternative.
   The transformer is not a part you can model from the drawing: drive the secondary from an
   ideal sine source of the drawing's stated voltage at 50 Hz and at 60 Hz, and say so.
   Regulators: behavioural models from the cached LM340 (7815) and LM79 (7915) sheets as
   proxies for the drawing's parts (dropout, line and load regulation, ripple rejection,
   current limit), each with a test against those sheets' figures, in `devices.rs` and
   `models.rs` with the device models' conventions.
3. **The supply run as a block** (`crates/ms20-lab`, a command and a test): loaded by the
   voice's own draw on each rail, measured from the voice's operating point in ngspice
   (the first run saw about 84 mA on +15 V, 12 mA on -15 V and 3 mA on +18 V; use those as
   resistive loads and say so), run until the reservoirs have settled, then 200 ms more.
   Report each rail's DC level, its ripple (peak to peak and the 100 or 120 Hz component), the
   raw +18 V node's level and ripple, and each regulator's headroom at the ripple's trough, at
   both mains frequencies and with C23 at both values. This shows whether the ideal rails
   (decisions D4 and D11) are a fair stand-in.
4. **`docs/circuit/power.md`**: how the supply works, the parts table generated from the code,
   the open readings, the assumptions (number them for the lead to merge into
   `assumptions.md`), and the results.
5. **Tests:** the netlist against the parts table, part for part; the regulator models against
   their sheets; the supply block converging and its rails within the regulators' sheet limits.
   `REQUIRE_NGSPICE=1`; every check fails on NaN and short input, and its target is the sheet's
   figure or the drawing's value written in the test, never the model's own field.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md` (the lead's), `crates/ms20-lab/src/blocks/`, `main`,
any other branch, any remote, `~/Code/ms20-reference` (read only), other repositories, the
machine's settings, other agents' processes. No push, no merge, no download.

## Done when

- `crates/ms20-circuit` holds the typed shape and the supply section; `ms20-lab` writes its
  netlist and its parts table from it (evidence: `docs/circuit/power.md`, the parts test).
- The supply block runs, and its rails, ripple and headroom are tabulated for both mains
  frequencies and both C23 values (evidence: `docs/circuit/power.md`).
- `REQUIRE_NGSPICE=1 cargo test --workspace`, `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets -- -D warnings` pass in debug.
- `docs/work/power-report.md`: at most 40 lines of plain prose: what was done, the evidence,
  what failed, and the commits.

Commit as you go on your branch, `w/power`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one failure, or anything
outside this task: stop, commit, and write the report. Never answer a failure by tightening
tolerances or by adding experiments.
