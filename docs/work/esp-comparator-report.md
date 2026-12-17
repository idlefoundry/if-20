# Comparator report

Made on the Linux workstation with ngspice 47 on 2026-10-07, on w/esp-comparator.
The uPC339 state is in Norton form, retaining its capacitor and full-strength equation.
All 25 device tests pass; 159 printed measurements differed only by one rounding unit of saturation.
The 1 us state mutation fails the unchanged response bounds at 3.162837 us; restoring 0.43 us passes.
The qualified response remains 1.387794 us, sink 15.806479 mA and outward bias 25 nA.

The processor reaches its operating point by source stepping, with no singular-matrix warning.
The lead accepted only ordered dynamic and true gmin failures followed by completed source recovery.
esp_log_accepts_only_ordered_gmin_failures_recovered_by_source_stepping enforces that sequence.
It rejects added singular lines at all comparator nodes and a log missing source completion.
Every other warning, error, NaN diagnostic and incomplete or abnormal exit is rejected.
Raw vectors, endpoints, steps and finite values are checked again on cache reads.

The whole processor uses printed C5, midpoint signal level and trims, minimum low cut and maximum high cut/CV ADJUST.
Seven 0.4 V peak tones bracket following at 10.5 to 10.6 Hz and reach 8.393 V at 1150 Hz.
The low boundary is the filtered tone missing the drawn hysteresis threshold, not a manual input specification.
Slope is about 7.384 mV/Hz below the upper end and 7.298 mV/Hz at 1150 Hz; the difference is disclosed.
The 1150 Hz ripple reaches 8.4036 V; the untrimmed quiescent offset is -13.724 uV.
The named converter-range test checks all seven points, their timing pulses and the unchanged 1 mV settling bound.
Allowing 200 ms before measurement resolves the identified early pulse-width variation at 1 kHz.
The table, limits, reproduction command and cache evidence are in docs/circuit/esp.md.

REQUIRE_NGSPICE=1 cargo test --offline --workspace --no-fail-fast passes all 70 tests in debug.
cargo fmt --all -- --check and cargo clippy --offline --workspace --all-targets -- -D warnings pass.
Commits e9f04a6 and 29e7ef6 add the accepted gate and range measurement; evidence is in target/esp-comparator-evidence.
No push, merge, download, other card, section part, solver tolerance or off-limits file was changed.
