HI's filter mode is built, its distances from ngspice are measured and guarded, and its listening page is published; its worst block at the costliest settings misses the 34 % limit.
Branch w/rt-filter-hi-mode from origin/w/realtime (e7e7f57), this worker's checkout on the Linux workstation; nothing pushed or merged.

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
4. Listening: https://[local-host]:8443/rt-filter-hi-mode.html has ngspice, the higher quality and HI side by side at LP 7 PEAK 7, the EG2 sweep, and LP 6 PEAK 10 oscillating for 2 s. Each file is labelled with its measured distance.
   All twelve files were fetched from the Windows machine (lab-windows), and their SHA-256 matched the staged ones.

Checks: fmt and workspace clippy -D warnings pass.
REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast in debug (load 20 to 27): 230 passed, 1 ignored, 1 refused by its load guard (the chain test, "must be below 24"); run alone at load 20 at 22:15, it passed.
Commits: e1e4317, 94b2eb1 and this report's. No audio device, other branch, remote, part value, card, reference netlist or lead's file was touched.
For the circuit-plugin skill: a self-oscillating block costs more at a lower rate once it has under four steps a period, so measure a quality's cost at its costliest setting before calling it the cheaper mode.

## HI chooses its rate (D115; appended 2026-11-09, from 1311ae2 with origin/w/realtime merged)

1. HI (`Path::switching`, `Quality::Hi`) runs at twice the host's rate and at four times where the high-pass's predicted pair reaches 32.2 kHz, back below 31.9 kHz, at least 10 ms apart.
   The pair (`rev1::pairs`, the least damped pole pair at the operating point) is tabulated against each filter's control voltage when the panel is set (25 rows, 2.5 ms each), and read at control rate.
   The threshold is measured (cost.md): only there does four times get cheap (1.17 iterations a solve, the oscillation locked at four steps a period). Below it, four times costs more, and the low-pass alone never gains, so the rule uses the high-pass's pair alone.
2. The change carries the state exactly (`Rev1::switch_rate`): each capacitor's and junction charge's voltage and current, with both rates' equations prebuilt, and no allocation.
   Whole-sample delays and rings keep the model's time the same at either rate (latency 63 host samples).
   - Forced changes at LP 7 PEAK 7: within 99 dB of HI held at the new rate, with no jump beyond the held path's.
   - The high-pass swept through the threshold at PEAK 7: within 75 dB of the held path, and 0.95 dB of ngspice's 10 ms levels.
   `tests/hi_switch.rs` holds each figure.
3. Shortfall: at PEAK 10 the high-pass oscillates above the band (33 kHz in ngspice), locked to the step at either rate. The rates' oscillations hold different means inside it (1.331 against 1.394 V), so each change leaves a 0.18 V thump that the coupling capacitors remove over tens of milliseconds.
   Held at twice, HI reaches 0.20 V over the same span by itself. No rate follows ngspice there (20 to 34 dB in 10 ms levels).
   The thump is guarded at its size and labelled on the page.
4. Shortfall: at PEAK 10, CUTOFF 9.6 to 9.9 (the pair 26 to 31.6 kHz), every rate takes 2 to 7.6 iterations a solve, with worst blocks of 1.6 to 4.1 ms; eight times is worse. No change of rate meets the limit there.
5. Not run: the paced bench of HI's path with the two switch sweeps added (`bench_filter_hi2.sh PERIOD 2 hi`). It queued for the lock for two hours behind other projects, then I stopped it by PID when another project asked every job to pause heavy work for the owner's real-time measurements. The debug workspace tests are not rerun for the same reason.
   Run in release, hi_switch passes. fmt and workspace clippy pass.
6. Listening: the page's new section (#switch) has both sweeps: ngspice, HI changing rate, and HI held at each rate, labelled. All 20 files were fetched from Windows (lab-windows) with matching SHA-256.
Commits: c2193d9, 44588e2 and this report's.

## Finishing the D115 round (appended 2026-11-09, from 1b240d7)

The paced bench of HI's path with both sweeps never got the exclusive lock. It waited 04:39 to 06:39 and 10:08 to 12:08 (each the longest background run allowed), and I stopped one try in between by PID.
Other projects held the lock shared without a gap: the SY-1 lab's reference batch, the 808 plug-in's audition renders (four two-hour ngspice jobs) and another ms20 worker's tests. The SY-1 session paused for me at 08:40, but the others kept it. Its figures are still owed; cost.md says so.
The debug workspace run with ngspice required, capped at 75 minutes (08:51 to 10:06, load 5 to 15): 30 tests passed and none failed, but the ngspice tests spent most of the cap waiting for a slot (the operating-point tests 55 minutes).
The tests the changes touch, in debug with ngspice required (10:06 to 10:07): the 23 unit tests, hi_rev1 (6), hi_rev1_ac (6) and hi_switch (3) all pass (rt-filter-hi-mode/switch/debug-tests.log).
fmt and workspace clippy -D warnings pass.
Commits: this one.
