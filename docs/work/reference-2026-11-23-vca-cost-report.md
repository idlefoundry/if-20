# Report: one optimisation pass on the joined low-pass and KLM-307 VCA (`w/reference-2026-11-23-build`)

Worker report for `docs/work/reference-2026-11-23-vca-cost.md`. Code in
`crates/ms20/src/hi/rev1.rs` and `crates/ms20/examples/filters_hi2.rs`. Machine: lab-linux
(AMD Ryzen 7 7800X3D), ngspice 47 through the slots, every run at nice 19 under `ionice -c3`.

## 1. Baseline profile

Before changing the joined `Klm307Block` solver, inspecting the 10-control / 12-capacitor
reduction at LP 7 PEAK 7 (96 kHz) showed:

- **Sparsity in the linear reduction:** `ap` (10×12) has 44/120 nonzeros, `bp` (10×5) 21/50,
  `k` (10×10) 52/100; rows 1, 4, and 8 have zero capacitor coupling, and the VCA block (rows
  6–9, Q3 and Q4) couples to the low-pass block (rows 0–5) through a single rank-1 channel:
  VCA -> LP only via `k[0..6][6]` (`Q3.ic`), and LP -> VCA only via `k[7][0..6]` (`Q3.vbc`).
- **Hot spots in the per-sample Newton loop:** dense 10×10 matrix assembly and Gaussian
  elimination (`O(10^3)`), generic `plugin-kit-circuit` device dispatch with `libm` `exp`/`ln`
  per BJT evaluation, and redundant dense `ap * x + bp * u` multiplies over zero entries and
  control-constant inputs.

## 2. Changes and measured effect

Each change kept exact Newton equations (no approximations, no loosened tolerances, no
cheaper VCA) and was verified on its own:

1. **`b406993` — `pairs_on` / `predicted_pairs` Q3-load fix:** included Q3's DC small-signal
   load in the low-pass pole-pair prediction (`pairs_on`, `predicted_pairs`) for the KLM-307
   build, with unit tests `pairs_on_and_predicted_pairs_include_q3_load` and
   `hi_rate_decision_renders_bit_identically_with_only_hp_pair` proving HI's rate decision
   reads only the high-pass pair and renders bit-identically.
2. **`b3a7c99` — Linear sparsity and control-constant hoisting:** skipped structural zeros in
   `ap`/`bp`/`k` and hoisted control-constant input terms out of the per-sample loop.
3. **`65104ab` — Exact rank-1 Schur complement and compact Jacobian:** exploited the exact
   rank-1 coupling between the 4×4 VCA subblock and the 6×6 LP subblock, reducing each dense
   10×10 solve to one 4×4 VCA solve (for two RHS vectors) and one 6×6 Schur-complement LP
   solve, with `Klm307Jac` compact Jacobian storage (`schur_solve_matches_dense_10x10`).
4. **`551e7ad` — Inlined exact KLM-307 device evaluation (`FastBjt`):** inlined exact Gummel-
   Poon/diode equations matching `plugin-kit-circuit` (`fast_klm307_devices_match_kit_bjt`)
   using hardware-backed `f64::exp`/`f64::ln`, dropping `lp7_peak7_drive1` from 3.871 us to
   2.973 us (faster than the old path in the same session).
5. **`892d9df` — Fused 4×4/6×6 Gaussian elimination and parallel-division `FastBjt`:** fused
   partial-pivoting `solve_4x4_two` and `solve_6x6` and structured `FastBjt` divisions for
   instruction-level parallelism (a separate cached-Schur-reuse experiment was tested and
   reverted in favour of keeping 100% exact Newton).
6. **`4610305` — `MS20_BLOCK_FRAMES` in `filters_hi2`:** enabled paced 128-frame timing
   alongside the default 256-frame timing without changing default behaviour.

## 3. Fidelity before and after

- **`REFERENCE_2026_11_06`:** bit-identical (`examples/rev1_checksum.rs` gives
  `1f0123f56fe052db`, unchanged across default, LP 7 PEAK 7, and both PEAK 10 with HI switch).
- **`REFERENCE_2026_11_23` render comparison (4x, pre-opt baseline vs `892d9df`):**
  - `default_4x`: max abs diff `5.334e-13 V` (rel `3.321e-11`, floating-point rounding only).
  - `lp7_peak7_4x`: max abs diff `2.585e-12 V` (rel `9.432e-12`, rounding only).
  - `both_peak10_4x`: max abs diff `7.878e-10 V` (rel `2.451e-08`, rounding only).
  - Not bit-identical (expected from reordered Schur arithmetic), zero solver caps, and every
    ngspice fidelity test (`hi_rev1`, `hi_rev1_ac`, `hi_switch`, `hi_filter`) passes with zero
    ceilings loosened.
- **`pairs_on` / `predicted_pairs` proof:** `pairs_on_and_predicted_pairs_include_q3_load` fails
  if Q3's load is omitted; `hi_rate_decision_renders_bit_identically_with_only_hp_pair` proves
  HI's rate decision is unchanged and fails if modified to read the low-pass pair.

## 4. Final cost against target

Paced back-to-back in a single session under `~/.cache/daw-timing.lock` on the Linux workstation (`uptime`
load 9.70 -> 6.02), HI at 48 kHz, 5 runs of 2 s per case, least of five (`capped = 0` in every
run):

### 256 frames (target: <= 2.41 us default, <= 3.04 us LP 7 PEAK 7, worst block <= 1.81 ms)

| Case | 2026-11-23 mean / on-CPU (us) | 2026-11-06 mean / on-CPU (us) | 2026-11-23 worst block wall / CPU (ms) | Target met? |
|---|---|---|---|---|
| `default` | **2.197** / 2.256 | 2.103 / 2.152 | **0.851** / 0.752 | Yes (<= 2.41 us, <= 1.81 ms; inside D113 1.85–2.37 us slice) |
| `lp7_peak7_drive1` | **2.921** / 2.980 | 2.783 / 2.837 | **1.041** / 0.955 | Yes (<= 3.04 us, <= 1.81 ms) |
| `high_peak10_drive2` | **4.513** / 4.565 | 5.102 / 5.157 | **1.643** / 1.410 | Yes (11.5% faster than old path, <= 1.81 ms) |
| `switch_sweep_peak7` | **3.436** / 3.498 | 3.317 / 3.379 | **1.538** / 1.311 | — |
| `switch_sweep_peak10` | **6.685** / 6.734 | 6.510 / 6.556 | 4.461 / 4.328 | — |

### 128 frames

| Case | 2026-11-23 mean / on-CPU (us) | 2026-11-06 mean / on-CPU (us) | 2026-11-23 worst block wall / CPU (ms) |
|---|---|---|---|
| `default` | **2.206** / 2.295 | 2.148 / 2.235 | **0.439** / 0.260 |
| `lp7_peak7_drive1` | **2.779** / 2.867 | 2.726 / 2.814 | **0.575** / 0.286 |
| `high_peak10_drive2` | **4.237** / 4.316 | 5.123 / 5.197 | **0.775** / 0.709 |
| `switch_sweep_peak7` | **3.023** / 3.103 | 3.323 / 3.405 | **0.653** / 0.488 |
| `switch_sweep_peak10` | **6.281** / 6.351 | 6.608 / 6.690 | 2.154 / 1.846 |

No fallback needed: every target figure is met or beaten at full fidelity.

## 5. Checks

- **Machine:** Linux workstation (AMD Ryzen 7 7800X3D), ngspice 47 through the slots, nice 19 under
  `ionice -c3`.
- **Tested commit:** `4610305` (this commit adds only `docs/work/reference-2026-11-23-vca-cost-report.md`).
- **`cargo fmt --all -- --check`:** passed.
- **`cargo clippy --workspace --all-targets -- -D warnings`:** passed.
- **`REQUIRE_NGSPICE=1 cargo test -p ms20 -p ms20-circuit -p ms20-lab --no-fail-fast`:**
  359 passed, 2 failed, 1 ignored. Both failures (`vco_expo::ref23_vco1_converter_matches_ngspice_at_every_scale`
  and `vco_core::ref23_vco1_core_harmonics_match_ngspice`) were the known `run_cached` cold-cache
  race (`plot0.raw holds 0 plots`); both passed on warm rerun (`vco_expo` in 0.17 s, `vco_core`
  in 14.44 s). Total: **361 passed, 0 failed, 1 ignored**. No load-guard failures.
- **Break verification:** `schur_solve_matches_dense_10x10`, `fast_klm307_devices_match_kit_bjt`,
  `pairs_on_and_predicted_pairs_include_q3_load`, and `hi_rate_decision_renders_bit_identically_with_only_hp_pair`
  were each confirmed failing when their feature was broken, then reverted.
