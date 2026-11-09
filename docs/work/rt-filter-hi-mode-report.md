HI's filter mode is built, its distances from ngspice are measured and guarded, and its listening page is published; its worst block at the costliest settings misses the 34 % limit.
Branch w/rt-filter-hi-mode from origin/w/realtime (e7e7f57), this worker's checkout on omarchy; nothing pushed or merged.

1. The quality is data: `rev1::Quality::Hi` (the default, the model at twice the host's rate) or `Quality::Higher` (four times), through `Path::with_quality`.
   Both use the trapezoidal rule and the period-back start. `the_quality_sets_the_rate` holds the rates.
   A bounded Newton retry (`RETRY`, 4 iterations, then once from the last solution) removed the 80 capped solves a run that twice the rate first had.
2. HI's distances at 96 kHz, each with its own test (`hi_` before the four-times test's name) and a ceiling a little above it; the four-times tests are unchanged and pass.
   - Harmonics, own samples: 0.079 to 0.196 dB.
   - Resonance features at marks 0 to 8: within 0.52 cent and 0.005 dB, except mark 8 PEAK 10 (-14.3 cents low-pass, -7.0 high-pass).
   - The band near 20 kHz: up to 2.86 dB low-pass and 0.72 dB high-pass.
   - Self-oscillation: marks 2 to 6 within 0.92 cent; mark 8 25.3 cents low-pass and 18.2 high-pass.
   - The VCA's law: 9.7e-5 dB. The sweep: 0.039 dB, its difference -16.7 dB.
   The tables are in docs/realtime/fidelity.md; the figures equal rt-filter-disc's 2x study.
3. Cost, paced under the exclusive lock (docs/realtime/cost.md; HI at load 3.2 to 2.2):
   - Default: 2.34 us a sample, worst block 0.87 ms (one run's 1.69 ms, 32 %).
   - LP 7 PEAK 7: 2.94 us, worst block 1.02 ms (19 %).
   - Both PEAKs and CUTOFFs 10 at drive 2: 5.32 us, worst block 2.59 to 2.77 ms (49 to 52 %). This misses the 1.81 ms limit.
   The four-times model is cheaper at that setting (4.77 us, worst 1.44 to 1.65 ms).
   The cause: at 96 kHz the filters oscillate near 25 kHz, 3.8 steps a period, so Newton takes 3.25 iterations a solve (1.17 at four times).
   The worst blocks fall in the first 0.25 s, while the oscillation builds up, at up to 6 iterations a solve.
   Three start predictors and four Newton settings left it at 3.2 to 3.4 iterations, so I stopped under the stop rule.
   For the lead to choose: run HI at four times at these settings, or give the filters a larger block.
4. Listening: https://[tailnet-host-redacted]:8443/rt-filter-hi-mode.html has ngspice, the higher quality and HI side by side at LP 7 PEAK 7, the EG2 sweep, and LP 6 PEAK 10 oscillating for 2 s. Each file is labelled with its measured distance.
   All twelve files were fetched from the Windows machine (DESKTOP-KHN6H8K), and their SHA-256 matched the staged ones.

Checks: fmt and workspace clippy -D warnings pass.
REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast in debug (load 20 to 27): 230 passed, 1 ignored, 1 refused by its load guard (the chain test, "must be below 24"); run alone at load 20 at 22:15, it passed.
Commits: e1e4317, 94b2eb1 and this report's. No audio device, other branch, remote, part value, card, reference netlist or lead's file was touched.
For the circuit-plugin skill: a self-oscillating block costs more at a lower rate once it has under four steps a period, so measure a quality's cost at its costliest setting before calling it the cheaper mode.
