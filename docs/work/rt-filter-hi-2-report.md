The REV 1 filters and VCA from their own equations are faithful but cost about five times their slice, seventeen at the costliest settings: the stop the brief names.
Branch w/rt-filter-hi-2 from 6d93f01, in this worker's checkout on omarchy; nothing pushed or merged.

The model is ms20::hi::rev1, derived in docs/realtime/filter-hi.md from the transcription's parts and cards at the default build.
Each Korg35 and the VCA is its linear network reduced once onto its nonlinear junctions: Q2 and Q3 (full Gummel-Poon with charges), Q1 as an open-emitter junction, D9 with D10, and Q19.
That is six Newton controls a filter and two in the VCA, solved by the trapezoidal rule with the analytic Jacobian at 192 kHz.
The JFET and PNP buffer and the op-amps are linearised, each approximation stated with its measured effect.
Each filter is prewarped at its static resonance, corner or oscillation; the path runs behind a new interpolator and the kit's decimator.

Against ngspice 47, with the model's own 192 kHz samples, harmonics 1 to 20 at the takes' drive are within 0.031 to 0.046 dB.
Every in-band resonance or corner at marks 0 to 8, PEAK 0, 7 and 10, is within 0.39 cent and 0.007 dB, except mark 8 PEAK 10 (1.4 and 3.3 cents).
Self-oscillation is within 0.31 cent at marks 2 to 6; mark 8 is 7.4 cents low-pass and 5.5 high-pass, a recorded shortfall (2.7 and 2.1 cents at 384 kHz).
The VCA's law agrees within 2.4e-5 dB from 0.5 to 10 V, and an EG2 cutoff sweep's 10 ms windows within 0.044 dB.
No solve reached its cap in any test or bench run; the Jacobian matches central differences to 2.8e-10.
Mark 10's resonances lie above the band and the prewarping. Each figure is in docs/realtime/fidelity.md with the named test and ceiling that hold it.

Paced at 256 frames and 48 kHz under the exclusive lock, the medians a sample were 6.1 to 6.9 us at the default panel and 6.1 to 6.3 at LP 7 PEAK 7.
Both PEAKs and CUTOFFs at 10 with drive 2 took 20.4 to 20.8 us, its worst block 7.7 ms against a 5.33 ms period.
Another program's DAW helpers loaded the machine to 13 to 20 throughout, outside the lock, so these are upper bounds.
At eight times the medians were 11.7, 10.7 and 23.9 us.
What costs it: about 1 us a step for the three blocks, four steps a sample; the two Korg35s' device evaluations take 0.35 to 0.4 us of each step.
The rest of each step is the 6 by 6 Newton solves and the histories' update, and resampling adds 0.28 us a sample.
The costliest case iterates six times a solve because its filters oscillate near 33 kHz.
What would change it, unmeasured: twice the rate (half the cost, about four times the warping); both filters in SIMD lanes, as the CA-72 pairs its filters; cheaper depletion charges; or a larger slice.
I recommend the lead put the slice against this fidelity to the owner, as cost.md's section sets out.

Checks: cargo fmt --check and workspace clippy -D warnings pass. Every ms20 test passes in debug with REQUIRE_NGSPICE=1.
REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast in debug, the three manual-patch tests skipped by name: 194 passed, 1 ignored (existing), 1 failed.
That one, native_chain_round_trip_cache_revalidates_tool_log_plot_and_hashes, refused to start under its guard "omarchy load must be below 24"; run alone at load 16 it passed.
The listening page https://[tailnet-host-redacted]:8443/rt-filter-hi-2.html has two labelled pairs, verified from the Windows machine.
Proposed for plugin-kit: an interpolator matching over::Half (hi/up.rs stands in), and Half skipping its zero taps.

Commits: 1802028, 80e3424, f02ce0d, 13411bb, cabba08, 01f6f00, 0a43600, c73740b, 51b62dc, 428a2dc and this report's.
No audio device, other branch, remote, part value, card or reference netlist was touched.
For the circuit-plugin skill: start a block model at the operating point of its input's first value, as ngspice's transient does, or start-up transients pass for model error; and prewarp a resonant filter at what is heard (its oscillation at high PEAK), checked in small-signal and transient tests alike.
