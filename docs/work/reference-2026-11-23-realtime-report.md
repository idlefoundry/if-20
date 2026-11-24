# The real-time models on `REFERENCE_2026_11_23`: worker report

Branch `w/reference-2026-11-23-build` (worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on omarchy),
from 6c8145b. Brief: `docs/work/reference-2026-11-23-realtime.md`. Every simulation is ngspice 47 on omarchy
through plugin-kit-spice's slots; every timing run under the timing lock held exclusively. Builds and tests ran at
nice 19 under `ionice -c3` with `CARGO_BUILD_JOBS=4`, offline, in the task's own `CARGO_TARGET_DIR`
(`~/.cache/ms20-rt23/target`). No other machine ran anything.

## 1. The survey (written before any change)

Every place in `crates/ms20` (at 6c8145b) that fixes a build, trim, part value or pot law.

### What the crate holds

The crate's HI models on this branch are the REV 1 filters with the early VCA (`hi/rev1.rs`, D109 to D117) and
EG2 (`hi/eg2.rs`'s contour with `hi/eg2_events.rs`'s events, D110 and D111). The rest of `src` is the
device-level Reference engine's adapter (`adapt.rs`), the LM13600 section fit (`lm13600.rs`, D107), the reduced
filter prototype of D105 and D106 (`hi/filter.rs`), the rejected EG2 candidates (`hi/eg2_hybrid.rs`,
`hi/eg2_logic.rs`) and shared numerics (`hi/lin.rs`, `exp.rs`, `expm.rs`, `up.rs`).

**The VCO cores are not on this branch.** The accepted VCO cores and pitch path (D118, D119) and the shapers
(D120) live on `w/rt-vco-hi-2` (7a6171f), which `w/realtime` (3f158f6) never merged: `git merge-base
--is-ancestor w/rt-vco-hi-2 HEAD` is false, and its `hi/vco_core.rs`, `vco_expo.rs`, `vco_reset.rs`,
`vco_prep.rs`, `pitch.rs`, `keyboard.rs`, `shapers.rs`, `total.rs` and `trigger.rs` are absent here. This task
may not touch other branches, so they are not re-verified here (question 1).

### Fixed builds, trims and parts

| Where | What is fixed | Effect on `REFERENCE_2026_11_23` |
|---|---|---|
| `hi/rev1.rs:38`, `BUILD` | `Build::REFERENCE_2026_11_06`, used by `Rev1::build`, `Rev1::set_panel` and `pairs` | the REV 1 HI path can only render 2026-11-06 |
| `hi/rev1.rs:39`, `TRIMS` | `Trims::REFERENCE_2026_11_06`, the same three uses | `Trims::REFERENCE_2026_11_23` equals it today, so no figure moves; a later trim would not flow |
| `hi/rev1.rs`, `LP.borrowed` | the low-pass block takes the early VCA's input, R123 6.2 kΩ and R121 220 Ω (`Section::VcaOutput`), as LP OUT's load | on `Vca::Klm307` those parts don't exist (R38 3.3 kΩ and R39 220 Ω take their place), so the path fails to build; the build report found this load moves PEAK 10's low CUTOFF pitch by up to 125 cents |
| `hi/rev1.rs`, `VCA_LINEAR`, `vca_lin` and Q19 | the VCA block is the early Q19 stage | there is no HI model of the KLM-307's 2SC945 pair (two transistors, C8 into IC-5's virtual ground) |
| `hi/rev1.rs`, `HP`, `LP`, `HP_CONTROL`, `LP_CONTROL`, `RAIL` | part lists by designator, every value read from the typed parts | values flow from `circuit::parts_with`; the lists assume FILTER TYPE REV 1 (`Filters::Korg35`) |
| `hi/filter.rs:61` (the D105 prototype, not the HI path) | `Build::REFERENCE_2026_11_06` with its trims | experimental only; reads the whole three sections through the adapter |
| `lm13600.rs:58` (the D107 fit) | `Build::REFERENCE_2026_11_06_REV2` with its trims, as the fit's bench | a device fit: only the LM13600 section's transistors enter; none of the new build's parts touch it |
| `hi/eg2.rs`, `hi/eg2_events.rs` | nothing fixed in `src`: both take `(panel, trims, build)` and read R169, R181, the time rheostats' tracks, C40 to C43 and the device cards from `circuit::parts_with(&[Section::Eg2], ..)` | the new build's R181 39 kΩ, R169 4.12 kΩ and the seven tracks reach the model; it was accepted (D111) on `Build::DRAWING`, whose EG2 equals 2026-11-06's |
| `hi/eg2_hybrid.rs`, `hi/eg2_logic.rs` | the same, parameterised | rejected candidates, not re-verified |
| `adapt.rs` | build-agnostic: it adapts whatever typed parts it is given | the KLM-307 cards are already in its device library |
| tests and examples | `tests/common/mod.rs` (the lab bench at 2026-11-06), `tests/hi_filter.rs`, `tests/adapt.rs`, `examples/listen_filter_hi2.rs`, `filters_drive.rs`, `lm13600_fit.rs` at 2026-11-06; every EG2 test and example at `Build::DRAWING` with `Trims::FACTORY` | no test runs the new build |
| `tests/common/mod.rs:172`, `tests/hi_filter.rs:133`, `examples/listen_filter_hi2.rs:70` | the ngspice run cache under the worktree's own `target/rt-filter-hi/test-cache` | not this task's directory; it must follow `CARGO_TARGET_DIR` |

### Pot laws: panel marks to fractions

The real-time path never converts a mark. `ms20_circuit::Panel` holds electrical fractions (`panel.rs`: "Pot
settings are electrical fractions"), and every HI model takes a `Panel`. The conversion from a dial mark through
the build's taper exists only in the lab, `ms20_lab::patches::Control::taper` and `Control::electrical_with`,
and `ms20-lab` is only a dev-dependency of `ms20` (it carries ngspice). So `Tapers::Reference20261123`'s measured
laws (`part::MeasuredLaw`, on each pot's `Kind::Pot { taper }`) never reach the real-time path: a caller setting
CUTOFF 7 would have to know the law itself.

### Two things the brief expects

- **The VCA:** no HI model of `Vca::Klm307` exists (above).
- **PWM IN:** the PW threshold (VR9 and its top) belongs to VCO 1's shapers, which are not on this branch.

