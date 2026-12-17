# Council fixes report, 2026-11-09

Branch `w/council-fixes`, based on `origin/w/realtime` at `947d740`; no push or merge.
All runs were on the Linux workstation, at nice 19 and idle I/O, four Cargo jobs, the task's own target/cache, offline Cargo and the shared ngspice runner.

1. Missing requested cut parts now fail. Each filter/VCA has its drawn loads; native KLM-307 receivers retain necessary replays. The cuts and qualification limits are in `docs/circuit/block-chain.md`. Tests: `requested_cut_parts_must_exist_in_the_selected_build` and `every_cut_retains_connected_loads_for_both_filters_and_both_vcas` (all combinations, local fixtures, complete decks, terminal connections and duplicate identities). Commits: `90f774c`, `ad3eda6`, `a2238c4`.
2. CD4007's unchanged 2.5 pF is explicitly assumed, with the pins 5/9 VSS topology and VDD modelling choice. A6/A30 are corrected; the historical source claim is withdrawn. Test: `cd4007_channel_pad_charge_is_an_explicit_assumption`. Commits: `575d14a`, `2d86d66`.
3. Dial conversion reads typed tapers, including C on ESP VR5/VR6 and B on KLM-307 HP MG/later VCA VOLUME. The assumed C curve and convention source are in `docs/circuit/panel.md`. Tests: `dial_laws_follow_each_builds_typed_tapers_and_preserve_esp_track_direction` and the retained-manual-gate test. Historical decks stay identical because ESP is inactive. Commits: `e7949b1`, `030ef0a`.
4. The reverse-beta assumption regression now uses 3.6 V reverse E–B, explicitly checked below 5 V; it passes for both cards. Test: `korg35_reverse_gain_assumption_regression`. Commit: `f5acf9c`.
5. The five pulse cases completed. Named reset variants meet cached sheet bounds but retain underdetermined reverse/storage assumptions; this tests one admissible pair. Tests: `experimental_reset_cards_meet_cached_sheet_rank_capacitance_and_frequency_limits`, both pulse-study guards and the retained-deck identity test. Commits: `4073951`, `89da205`.

| Case | Saw peak, V | Margin, mV | Pulse RMS, mV | Against VCO 1 saw, dB | Comparator minimum, V |
| --- | --- | --- | --- | --- | --- |
| As now | 2.748880 | 42.880 | 8.053 | -30.901 | 9.736 |
| Sheet reset variants | 2.773651 | 67.651 | 15.795 | -25.050 | 3.255 |
| Timing resistance 0 Ω | 2.781226 | 75.226 | 24.544 | -21.222 | 0.972 |
| CHGTOL 1e-18, TRTOL 1 | 2.750875 | 44.875 | 9.174 | -29.769 | 9.321 |
| Combination | 2.763083 | 57.083 | 17.215 | -24.302 | 6.318 |

The loaded threshold is 2.706000 V; VCO 1 saw RMS is 0.282513 V. Both mixer wipers are electrical 0.5 in separate 600 ms runs, measured over 590–600 ms. No case crosses comparator zero: none makes a full bipolar pulse. No default, drawn part or trim changed. The owner and lead decide any following change. Exact decks, logs, hashes and method are in `docs/work/council-fixes-evidence/`; raw files remain in the named Linux workstation cache. No listening audio was generated.

6. `docs/work/clone-session-3-plan.md` gives where/how to measure saw, threshold and duty at two pitches, every EG2 control separately, both filter dials and VCA gain versus measured EG2 volts, with the decision each settles. It distinguishes clone evidence from original-unit questions. Commit: `72e250d`.

Validation passed on the committed code: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` in debug (242 passed, zero failed, one pre-existing ignored calibration test). The final cut and three pulse-study guards also pass. Exact commands, environment and logs are in `docs/work/council-fixes-evidence/validation.json`.

Earlier full and patch-only attempts refused `cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool` and `every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start` at shared load ≥24. Once admitted, all 13 patch tests passed, then the complete workspace passed. No gate was bypassed. The standard command leaves `factory_adjustments_are_rederived_and_match_stored_trims` ignored; it was not run separately.

Lead proposal: record D99's capacitance rationale as withdrawn under A30 and retain the unchanged defaults; the pulse study supplies no complete pulse or uniquely identified reset card. The new later-production cut constructions still need numerical replay qualification.
