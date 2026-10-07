Main is merged into w/convergence at 3ba25bb, including the adopted generic BJT set D38 and R169 correction D35.
The requested converter settling change cannot be justified by the bounded evidence. Production timing and every guard remain unchanged.
The retained deck, log, measurements and checks are in docs/work/esp-settling/README.md.

One 1150 Hz, 0.4 V peak converter run extends the reviewed 400 ms deck to two seconds on omarchy, ngspice 47.
The ideal rails, panel, midpoint trims, printed C5, temperature, cards, Gear order 2, default tolerances and 5 us maximum step are unchanged.
The kit owns the four shared slots and timing lock; the process has a 600 CPU-second limit.
It completes with accepted ESP log, finite-vector, rail, saved-step and endpoint checks, using 308.325 child CPU seconds.
There are 1691024 accepted and 500118 rejected points, a rejected fraction of 22.824536 percent; the minimum saved step is 71.566975 ps.

The measurement window remains the stated constant 100 ms, exactly 115 cycles at 1150 Hz.
Adjacent window means use time-weighted integration with linear interpolation on the native samples.
The original 200–300 and 300–400 ms pair reproduces a -1.363694 mV difference against the unchanged 1 mV guard.
The 500–600 and 600–700 ms pair differs by only -0.070489 mV, but the 700–800 and 800–900 ms pair then differs by 6.231341 mV.
The final 1800–1900 and 1900–2000 ms pair still differs by 2.027549 mV. No persistent settling time is established within two seconds.
Scanning pairs at each input-cycle boundary finds a worst later difference of 8.176168 mV.
Later final means range from 8.413430680 to 8.423010787 V, also exceeding the test's separate 8.4 V mean-range ceiling.
An isolated passing pair would conceal later drift and still miss that range guard; no wait is selected from it.
These are observations within the bounded trace, not an assertion about infinite-time settling or a diagnosis of the remaining variation.

Formatting and Clippy pass. REQUIRE_NGSPICE=1 cargo test --offline --workspace --no-fail-fast finishes with 106 passes and one failure.
All 31 device tests and the actual D28 voice gate pass. Only esp_converter_tracks_from_the_hysteresis_boundary_to_the_manual_cv_range fails.
Its exact error remains: previous 8.419066156 V, final 8.417702468 V, difference -0.001363689 V.
The first suite attempt's wrapper tried to raise the voice's inherited 120-second CPU limit and exited before ngspice; this launcher error is corrected.
The authoritative full rerun preserves lower limits, including the voice's 120 seconds; other processes have a 600-second maximum.
Every suite and doc test finishes. The full workspace cannot be reported as passing, and no longer wait is claimed to fix the converter.
No guard, card, part, trim, solver option, calibration or study setting changes; no further circuit experiment follows.
The bounded evidence and final report are committed; work stops here for the lead's next decision.
