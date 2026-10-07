# Comparator report

Made on omarchy with ngspice 47 on 2026-10-07, on w/esp-comparator.
The uPC339 state now has a physical 430 ohm resistor and target / 430 current source.
Its 1 nF capacitor and full-strength state equation are unchanged.
All 25 device tests pass before and after; 159 printed measurements were compared.
Only the twice-printed 4 mA saturation measurement differs, by 2.8e-17 V.
Response remains 1.387794 us, sink 15.806479 mA and outward bias 25 nA.
The 1 us state mutation fails upc339_proxy_response_saturation_sink_and_bias at 3.162837 us.
The unchanged response bounds are 1.17 to 1.43 us; restoring 0.43 us passes.

The default processor finishes 5 ms with 2508 points and no singular-matrix warning.
Both gmin methods still warn that they failed; source stepping then completes normally.
Those warnings occur before source stepping and name neither a node nor a multiplier.
The complete log and operating point are recorded in docs/circuit/esp.md.
No second form, solver adjustment, initial condition or new wider fixture was tried.
The manual pages 2 and 3 give filter ranges and CV OUT 0 to 8.4 V, not a converter input range.

The brief's no-warning rule now rejects every warning, including recovered gmin failures.
esp_log_rejects_all_warnings_errors_and_incomplete_stepping enforces the new gate.
The processor's hysteresis check allows either stationary latch polarity inside the drawn band.
Before the stricter gate, all 69 workspace tests pass with the Norton card and that correction.
After it, REQUIRE_NGSPICE=1 cargo test --offline --workspace --no-fail-fast has 64 passes and 5 failures.
All five reject the same recovered dynamic gmin diagnostic; converter-wide tracking is unfinished.
Formatting and strict workspace clippy pass in debug; the tree has its own target directory.
Evidence logs are in target/esp-comparator-evidence; no device simulation cache was used.
Propose that the lead admit only the exact recovered gmin sequence, with no singular exception.
Stopped under the brief's remaining-warning condition; no push, merge or off-limits edit was made.
