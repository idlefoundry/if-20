# The VCO branch merged, and the VCO models on `REFERENCE_2026_11_23`: worker report

Branch `w/reference-2026-11-23-build` (worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation),
from fe4a08e. Brief: `docs/work/reference-2026-11-23-vco-merge.md`. Every simulation is ngspice 47 on the Linux workstation
through plugin-kit-spice's slots, and every timing run is under the exclusive timing lock. Builds and tests ran
at nice 19 under `ionice -c3` with `CARGO_BUILD_JOBS=4`, offline, in the task's own `CARGO_TARGET_DIR`
(`~/.cache/ms20-vcomerge/target`). No other machine ran anything. Evidence is in
`docs/work/reference-2026-11-23-vco-merge-evidence/`.

## 1. The merge (Part 1)

`git merge w/rt-vco-hi-2` (7a6171f, merge base 23c1133) is commit 8b92e33. Before merging I read the branch's
reports (`docs/work/rt-vco-hi-2-report.md`, `rt-vco-hi-report.md`) and its cost and fidelity sections. The code
merged cleanly except for one line. Four files conflicted, one more than the brief's trial merge found:

| File | This line | The VCO branch | Resolution |
|---|---|---|---|
| `crates/ms20/src/hi/mod.rs` | `pub mod pw;` | `pub mod pitch;`, at the same place | both modules, in order |
| `docs/realtime/cost.md` | the rt-filter-hi-mode sections (the quality setting; the rate chosen from the settings) | its sections (the reset precursor; the cores; the whole pitch path; the locked bench) | both kept, this line's first. They are separate measurements of separate paths; no figure is measured twice |
| `preview/listening/index.html` | the rt-filter-hi-mode link | the rt-vco-hi-2 link | both links |
| `scripts/publish-listening.sh` | the rt-filter-hi-mode staging block | the rt-vco-hi-2 staging block | both blocks, each closed by its own `fi` |

The script passes `bash -n`. Run with `MS20_LISTENING_ROOT` pointed at a scratch directory, it staged every page:
28 rt-vco-hi-2 files and 18 rt-filter-hi-mode files. Nothing was published. `cargo check --workspace
--all-targets` passed on the merge. Nothing needed the owner's decision, so the merge was committed rather than
aborted.

## 2. What competed, and how it was settled

| What | Where (on the merge) | Settled by (03aecfd) |
|---|---|---|
| Two PW reference paths: the shapers' fixed list `["R10", "R11", "VR9", "R12"]`, and `hi::pw::PARTS` with the PWM IN normal | `hi/shapers.rs` | the shapers read `pw::PARTS`, the normal included where the build has the jack, and check that every part is present (the old `subset` dropped missing names without a word). On 2026-11-23 the old list cut VCO 1's divider from VR9's top: the threshold at PW 0 was 60 µV, against 2.82 mV |
| Fixed trims: the reset parts, core parts and loaded-core parts were read at `Trims::REFERENCE_2026_11_06` whatever the build | `hi/vco_reset.rs`, `hi/vco_prep.rs` | the calibration's trims |
| The keyboard read through `circuit::keyboard::parts`, the drawing's C6 (220 nF) and taper on every build | `hi/keyboard.rs`, `hi/pitch.rs` (`portamento_tau`), `hi/trigger.rs` | the build's keyboard section (`section_with`, or `parts_for_keys_built` with the build's taper and C6), so 2026-11-23's 270 nF reaches portamento |
| Fixed builds: `keyboard_deck::BUILD` and `TRIMS` | `hi/keyboard_deck.rs` | removed; the bench takes a calibration |
| Builds and trims passed as separate arguments, or a build alone | every VCO constructor | `&Calibration` (below) |

No model was defined twice. The VCO branch's one change to this line's code, `rev1::Block::initialise_at_rest` and
`adapt::jfet` made `pub(crate)`, doesn't compete with anything here.

## 3. The VCO models on a `Calibration` (Part 2, steps 1 and 2)

Every VCO model's constructor takes `&Calibration` in place of a trims and build pair, or a build alone. That
covers `vco_reset::parts` and `Reset::new`, `vco_prep::core_parts`, `loaded_parts`, `Net::new`, `Net::at` and
`without_device_charges`, and `CoreMap::prepare`, `prepare_at`, `shared` and `shared_at`, whose shared maps are
now keyed by calibration. It also covers `vco_expo::parts`, `Converter`, `Table` and `pitch_control`, plus
`keyboard::cv_parts`, `steady`, `buffered` and `Keys`. The rest are `total::Bus`, `trigger::Trigger`,
`PitchPath::new`, `with_shapers` and `portamento_tau`, `Shapers::new` and `prepare_glitch`, and the
`keyboard_deck` bench. A network built from given parts (`Net::with_parts`) has no calibration, and asking it for
one is an error. No constant build or trims remains in the VCO modules outside their unit tests.

`calibration::from_env` reads `MS20_CALIBRATION` (`drawing`, `2026-11-06` or `2026-11-23`; unset, `DEFAULT`).
The 27 VCO examples and cost benches use it, as the filter benches already did.

**The 2026-11-06 render is bit-identical.** `examples/vco_checksum.rs` hashes the bits of every output sample of
`PitchPath`: with both VCOs' shapers at the default panel and at a moved panel (PW 0.5, ranges 2 and 4, PITCH
0.8, MASTER TUNE 0.3, portamento 0.3, a key sequence and the release), and without the shapers at the top C.
It also hashes the trigger, portamento's time constant at three settings, the keyboard's offline steady state,
and both cores' maps. I built it against the old API on an export of 8b92e33 (`git archive`, not a worktree),
and against the new one at 03aecfd (`checksum.log`):

| Run | home-shapers | moved-shapers | top-core | trigger, portamento, keyboard, maps | all |
|---|---|---|---|---|---|
| 8b92e33 (the merge) | 946bba5e3b93093e | a8cce717b0ccd19e | 5a91507fe35cba62 | e5571c372789dd53 | 6863bf0a03156a04 |
| 03aecfd, `DEFAULT` and `2026-11-06` | the same | the same | the same | the same | 6863bf0a03156a04 |
| 03aecfd, `2026-11-23` | e235c6904f3f42fb | 91d46496b4b08038 | d4a94fede32ac0d4 | be375f10d1b6c3c4 | 4a019512263304ac |

**The PW reference on 2026-11-23.** `the_pw_reference_is_the_builds` is a new unit test in `hi/shapers.rs`. It
checks that the shapers' comparator threshold equals `pw::reference`'s at PW 0, 0.5 and 0.9 on both builds.
They agree within 1e-10 V (ceiling 1e-9 V), and VR9's top is 2.7667 V on 2026-11-23 against 3.4886 V on
2026-11-06. With the normal dropped, it fails at 2.76 mV (`broken-pw-normal-dropped.log`).

## 4. Each VCO model against ngspice on both builds (Part 2, step 3)

Every VCO test is now a function of the calibration. Its 2026-11-06 test keeps the VCO branch's cases and
ceilings, and a `ref23_*` twin runs 2026-11-23 with the same ones. A ceiling moves only where a figure exceeds
it, with the reason in the test. Every reference ran from a cold cache (the tests' caches now follow
`CARGO_TARGET_DIR`; they used to write to the worktree's own `target/`). Logs: `first-fast.log` and
`first-heavy.log` (07:2x to 08:00, load 5.6 to 22), and `second-ref23.log`.

What 2026-11-23 changes for the VCOs: R55 at 36 kΩ (VCO 2's PITCH, in its converter), R69 at 19.8 kΩ (VCO 2's
pulse threshold), the PWM IN normal with R10 at 402 kΩ (VCO 1's PW divider), C6 at 270 nF (the keyboard's hold
and portamento), and the tapers. The tapers are metadata for dial marks; the models take electrical fractions, so
the tapers change no figure here.

| Model, test (ceiling) | 2026-11-06 | 2026-11-23 | Verdict on 2026-11-23 |
|---|---|---|---|
| Cores at the reset, `vco_core`: pitch (0.01 cent), threshold (40 µV), top (15 µV), rise (0.3 ns) | VCO 1 0.0077 cent, VCO 2 0.0068; 0.029 mV; 0.0094 mV; 0.22 ns | identical | pass |
| Cores with buffer and cascode: the same ceilings | 0.0077, 0.0069 cent; 0.029 mV; 0.0097 mV; 0.22 ns | identical | pass |
| Cores' harmonics 1 to 20 (0.02 dB) | 0.0157 (VCO 1), 0.0036 and 0.0037 dB (VCO 2) | identical | pass |
| Largest alias below 20 kHz (−130 dB) | −133.1 dB | −133.1 dB | pass |
| Converters, `vco_expo` (1e-4 cent); tables (0.001 cent) | 0.00002 cent; 0.00080 and 0.00079 | 0.00002 cent; 0.00080 and 0.00079 | pass |
| Keyboard CV, `keyboard_cv` (0.0003 cent) | 52 nV; 0.00012, 0.00009 cent | identical | pass |
| MASTER TUNE and PITCH, `pitch_controls` (0.004 cent) | 0.0027 cent | **0.0060 cent** | bounded shortfall, ceiling 0.007 |
| Portamento, `portamento` (47 %, 4.2, 8.2, 13.5 %) | −45.3 %, +3.84, +7.77, +12.98 % | −39.5 %, +3.91, +7.85, +13.07 % | pass (the recorded shortfall's ceilings) |
| Trigger, `trigger` (7 µs, 1 mV) | 5.43 µs, 0.023 mV | 5.43 µs, 0.023 mV | pass |
| Whole-section pitch, `vco_pitch` (VCO 1 0.05, VCO 2 0.012 cent) | VCO 1 0.0286 (16 cases), VCO 2 0.0113 | VCO 1 0.0286 (**15 cases**), VCO 2 0.0107 | pass; one case left out |
| Saws, `shapers` (0.02 dB) | 0.0151 dB | 0.0055 dB (5 cases) | pass |
| VCO 1 triangle: C-1 (0.055), C-3 (1.25), C-4 (2.9 dB) | 0.0489, 1.1833, 2.7547 dB | 0.0489, 1.1833 dB, **left out** | pass where run |
| VCO 1 pulse: C-1 (0.125), C-3 PW 0.5 (0.17), C-4 (0.2 dB) | 0.1130, 0.1551, 0.1806 dB | 0.1143, 0.0449 dB, **left out** | pass where run |
| VCO 2 pulse: C-1 (1.95), C-3 (0.21), C-4 (0.1 dB) | 1.8261, 0.1932, 0.0918 dB | **1.9733**, **0.5018**, 0.0656 dB | bounded shortfall at C-1 and C-3, ceilings 2.1 and 0.55 dB |
| Reset precursor, `vco_reset` (rejected; rejection evidence) | rejected at its cap, as recorded | not run: the same parts | — |

No solve stopped at its cap, and no follower Newton capped (`shapers` asserts both).

**Why the cores, converters and keyboard CV are identical.** The cores' networks are the same parts on both
builds. The new test `the_cores_networks_are_the_same_on_both_builds` shows it, and it fails when R10 is added to
VCO 1's core (`broken-cores-networks.log`). So 2026-11-23's core decks are 2026-11-06's, and its maps, prepared
again from its own parts, give the same figures. VCO 2's converter does change (R55), but the model and the deck
change together, so its figure stays at 0.00002 cent. The keyboard's CV is a DC state, which C6 doesn't touch.

**MASTER TUNE and PITCH: the cause, found by one experiment.** R55 at 36 kΩ makes PITCH's shift of
`exp_control` ±41.5 mV, against ±20.0 mV on 2026-11-06. The model's error grows in proportion: 0.145 cent a volt,
against 0.135. The model builds its converter table at PITCH 0.5 and enters PITCH as a shift of `exp_control`
(`Table::shift`). Rebuilt at each case's own panel, the table is within 0.00006 cent at every PITCH on both
builds (`probe-pitch-own-table.log`). So the shortfall is the shift approximation, carried to a range twice as
wide. It's still 16 times inside the brief's 0.1 cent. A table per PITCH setting takes about 2.5 s to build, so
it can't follow a moving knob; a second-order term in the shift could. I didn't try either (question 3).

**VCO 2's narrow pulse: the same recorded mechanism.** R69 at 19.8 kΩ moves the threshold, so the pulse's width
and its spectral null move. Per-harmonic figures are in `probe-shapers-pulse.log`:
- At C-1 the worst figure is at the null on both builds: 1.97 dB at the 18th harmonic (−47.2 dB) on
  2026-11-23, against 1.83 dB at the 19th (−41.7 dB) on 2026-11-06. Away from the null both are within about
  0.15 dB.
- At C-3 the null comes inside the 20 harmonics on 2026-11-23 (the 19th at −40.6 dB). The worst figures are
  0.50 dB at the 18th (−28.4 dB) and 0.42 dB at the 19th, with harmonics 1 to 10 within 0.04 dB. On
  2026-11-06 the null lies above the 20th, and the worst figure was 0.19 dB at the 19th (−26.5 dB).

What remains of each edge's timing (a fraction of a microsecond, the VCO branch's recorded shortfall) weighs
most near the null. Nothing in the model changed.

**One case left out: VCO 1 with 1 section at C-4 (8.38 V, PW 0) on 2026-11-23.** ngspice on the Linux workstation (KLU) stops
that section at 22.05 ms with "timestep too small" at Q5, the cascode JFET. It does this in both the pitch test
and the shapers test, which share the deck up to their saves. This is how it stopped 2026-11-06's VCO 1 at C-3
with PW 0, which the VCO branch left out of `shapers`. On 2026-11-23 VCO 1's section differs from 2026-11-06's
only in the PW divider: R10 at 402 kΩ, and the normal's 0.1 Ω contact as an extra node. I didn't change the
reference's solver to make it run. The model's side of that case is covered elsewhere: VCO 1's converter and core
are the same parts on both builds, and its pitch at the other 15 cases matches 2026-11-06's to 0.00004 cent.
VCO 1's saw, triangle and pulse at C-4 on 2026-11-23 are unverified (question 2).

**A check that sees a model ignoring its calibration.** `vco_expo` and `pitch_controls` build their ngspice decks
from the model's own `vco_expo::parts`. So a model that read the wrong build would carry its deck with it, and the
test would still pass. To show this, I made every VCO module read 2026-11-06's build whatever its calibration
(`broken-models-read-2026-11-06-full.log`). The 2026-11-23 portamento (−50.7 %), shapers (VCO 1's pulse
23.7 dB, VCO 2's up to 22.9 dB) and VCO 2 pitch (0.129 cent) tests failed. The converter and PITCH tests passed,
for the reason above. The keyboard CV and trigger tests passed because neither path has a part 2026-11-23
changes. The new test `vco_parts` checks the parts directly, without ngspice:
- VCO 2's converter has R55 at 75 or 36 kΩ;
- the keyboard's CV path has C6 at 220 or 270 nF;
- VCO 2's comparator reference follows R69, within 2 mV of the bare divider (the bias current moves it about
  1 mV);
- portamento's time constant moves by exactly 270 over 220 at three settings.

With the same break it fails, on R55 at 75 kΩ against 36 kΩ (`broken-vco-parts-models-read-2026-11-06.log`).

## 5. Cost (Part 2, step 4)

The per-sample code didn't change. The work moved only into the constructors, and the 2026-11-06 render is
bit-identical, so 2026-11-06's cost is unchanged by construction. I re-timed the pitch path on both builds with
`scripts/realtime/bench_pitch.sh` (`MS20_CALIBRATION`, the exclusive lock, three 2.1 s runs a case, 256 frames
at 48 kHz, release). The core bench (`vco_core_cost`) wasn't re-run, because both builds' maps come from the same
parts.

Under the lock 08:22 to 08:24, at load 25 to 28 (other projects' processes that take no lock), with no
allocations in any timed block (`cost/`). The figures are the mean wall time a sample over three runs, and
the worst block's CPU time:

| Case | 2026-11-06 | Worst, CPU | 2026-11-23 | Worst, CPU | cost.md (47192a4, load 4 to 6) |
|---|---|---|---|---|---|
| The path, held C-3 | 0.044 to 0.046 µs | 29 µs | 0.041 to 0.046 µs | 25 µs | 0.058 to 0.067 µs |
| The path, top C at 4' | 0.083 to 0.089 µs | 110 µs | 0.067 to 0.074 µs | 113 µs | 0.18 to 0.25 µs |
| The path, legato line | 0.31 to 0.35 µs | 87 µs | 0.31 to 0.33 µs | 90 µs | 0.28 to 0.34 µs |
| With both VCOs' shapers, held C-3 | 0.67 to 0.73 µs | 187 µs | 0.65 to 0.72 µs | 181 µs | 0.57 to 0.58 µs |
| With shapers, top C at 4' | 1.70 to 1.78 µs | 482 µs | 1.83 to 1.94 µs | 534 µs | 1.58 to 1.64 µs |
| With shapers, legato line | 0.82 to 0.89 µs | 267 µs | 0.90 to 0.93 µs | 288 µs | 0.77 to 0.78 µs |

- **On 2026-11-06 nothing changed.** It's the same code, and its figures with the shapers run 6 to 17 % above
  cost.md's at a load five times higher.
- **On 2026-11-23** the path costs the same without the shapers. With them it costs about 5 to 8 % more at the
  top C and on the legato line; at the top C the ranges don't overlap (1.83 to 1.94 against 1.70 to 1.78 µs).
- **Budgets.** With the shapers the path stays over D114's 0.6 µs on both builds, as D120 recorded. Every
  worst block's CPU time is within 10 % of the 5.333 ms period. The wall-clock worst blocks, up to 2.5 ms, were
  preemption at that load.
- I appended a section with this table to `docs/realtime/cost.md`, and a 2026-11-23 note to `fidelity.md`.

## 6. Questions for the owner or the lead

1. **The listening page.** The merged rt-vco-hi-2 page is now staged by `publish-listening.sh`, beside
   rt-filter-hi-mode. The brief keeps publishing out of scope, so nothing was published, and the page still
   shows 2026-11-06 renders. Publish it as it is, or wait for a 2026-11-23 render?
2. **VCO 1 at C-4 on 2026-11-23.** ngspice on the Linux workstation can't run that section (section 4). The options:
   - (a) run that one deck on the Windows machine's ngspice 47 (SPARSE), by hand, as the VCO branch did for
     its own left-out case (its guards still take the Linux workstation's figures only);
   - (b) a VCO 1 case at C-4 with PW 0.5, if KLU runs it;
   - (c) leave it.

   I recommend (b), as a guard, because it stays on the Linux workstation.
3. **PITCH as a shift.** The model's error now reaches 0.0060 cent at PITCH's ends, within the brief but above
   2026-11-06's guard. A second-order term in `Table::shift` would likely recover it. I'd do it as a small
   follow-up, if the lead wants the old guard back.
4. **The default switch.** Nothing in the VCO path blocks it. With `DEFAULT` set to `REFERENCE_2026_11_23`, the
   VCO models build and render (`vco_checksum`), with the shortfalls in section 4. The blocker is still the
   KLM-307's VCA, the next task.
5. **For the lead's records (not mine to write).** D118 to D120's figures hold on 2026-11-23, except PITCH's
   guard and VCO 2's pulse at C-1 and C-3 (section 4), and VCO 1 at C-4 is unverified there. `docs/decisions.md`
   and `STATUS.md` are untouched.

## 7. Checks, commits, machines and scratch

All in debug on the Linux workstation, at nice 19 under `ionice -c3`, with `CARGO_BUILD_JOBS=4`, offline, in
`~/.cache/ms20-vcomerge/target`, `TMPDIR` under it, on 3fec65e's code (the report commit after it changes only
documents). Logs are in `final/`.

- `cargo fmt --all -- --check`: passes.
- `cargo clippy --workspace --all-targets -- -D warnings`: passes.
- `REQUIRE_NGSPICE=1 cargo test -p ms20 -p ms20-circuit -p ms20-lab --no-fail-fast` (08:34 to 09:11, load 7.7
  to 36): 347 passed, 1 failed, 1 ignored. The run exited 101.
  - `ms20`: 132 passed, 0 failed.
  - `ms20-circuit`: no tests of its own.
  - `ms20-lab`: 215 passed, 1 failed, 1 ignored. The ignored test is the existing slow
    `factory_adjustments_are_rederived_and_match_stored_trims`.
- **Failed only on the load guard:** `ms20-lab`'s `native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes`
  ("host load must be below 24"). Rerun alone with `--exact` at 09:21 (load 6.1), it passed (`rerun.log`). No
  other test failed.
- No two `ms20` tests sharing one deck raced on the cache in any run.
- The earlier runs (sections 3 and 4) are in `first-fast.log`, `first-heavy.log` and `second-ref23.log`. The
  2026-11-23 failures in them are the shortfalls and the left-out case recorded above, before their ceilings and
  case lists were written.
- **Every new check was seen failing with its feature broken:**
  - `the_pw_reference_is_the_builds` fails with the PWM IN normal dropped (2.76 mV off);
  - `vco_parts` fails with the models reading 2026-11-06's build (R55 75 kΩ against 36 kΩ);
  - `the_cores_networks_are_the_same_on_both_builds` fails with R10 added to VCO 1's core;
  - the `ref23_*` portamento, shapers and VCO 2 pitch tests fail with the models reading 2026-11-06's build
    (section 4 says which `ref23_*` tests can't see that break, and why);
  - the `ref23_*` tests first ran against 2026-11-06's ceilings and failed where section 4 records a shortfall
    (`first-*.log`).

Commits on `w/reference-2026-11-23-build`:
- 8b92e33: the merge, with its resolutions;
- 03aecfd: the VCO models on a `Calibration`, the PW reference through `pw::PARTS`, the tests on both builds, the
  checksum;
- 3fec65e: the 2026-11-23 ceilings, the left-out case, `vco_parts`, the first runs' evidence;
- the report commit: the cost and fidelity sections, the bench and final logs, and this report.

Machines: Linux workstation only (ngspice 47 through plugin-kit-spice's slots; the bench under the exclusive
`~/.cache/daw-timing.lock`). The Mac only edited files and drove ssh. I killed no process, opened no audio device,
and downloaded, pushed and merged nothing outside this branch. `w/rt-vco-hi-2` is untouched.

Scratch, deleted at the end after the evidence was copied: `~/.cache/ms20-vcomerge` (the task's target, the export
of 8b92e33 with its own target, logs, `TMPDIR`). /home had 291 GB free at the start. The worktree's own `target/`
was used only as the lab tests' run cache, which is known (the realtime report's question 4).
