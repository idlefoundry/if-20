# rt-vco-hi-2: the VCO cores with the reset as an event

**Step 1 holds, and VCO 2's core is done the same way; the rest of the pitch path stopped at the core's cascode.**
`ms20::hi::vco_core` runs each core's ramp in closed form at the converter's current over an effective capacitance.
It finds the threshold's crossing within the sample and resets at once to the end state a prepared map gives, the jump band-limited at 48 kHz by a 64-tap windowed-sinc step at its instant (no oversampling, 32 samples of latency).
The map (`CoreMap`, 34 entries from 0.1 to 400 uA) comes from `ms20::hi::vco_prep`, an offline variable-step Gear 2 solve of exactly the network `vco_reset::parts` reads, run to its steady cycle at each current.
It takes about 1.0 s a section on eight threads, once a process; nothing of it runs while playing.

**Against ngspice on omarchy**, at the currents of C-1 to C-4 at every scale (VCO 1 32.7 to 2093 Hz, VCO 2 65.4 to 4186 Hz):
- Pitch: within 0.0077 cent for VCO 1 and 0.0068 cent for VCO 2, by the resets and by the output (the brief: 0.1 cent).
- The reset: threshold within 0.029 mV, top within 0.0094 mV, 10 to 90 % rise within 0.22 ns.
- Harmonics 1 to 20 below 20 kHz: within 0.0157 dB (VCO 1) and 0.0036 dB (VCO 2); the largest alias below 20 kHz at 3954 Hz is -133.1 dB (the CA-72: -70 dB).
Each figure has a test and a ceiling a little above it (`crates/ms20/tests/vco_core.rs`; tables in `docs/realtime/fidelity.md`).

**Causes found on the way, each by one experiment with a mechanism.**
- ngspice gives every BJT a GMIN from its substrate to the internal collector (NPN) or base (PNP); plugin-kit's `BjtP` has none.
  On the reset's floating nodes those picoamperes place the threshold: without them, 2.7 cents at 2 uA. The offline network adds them.
- The reference itself was not converged: with ngspice's default CHGTOL its period followed the longest step by 0.02 to 0.05 cent and differed between omarchy's and the Windows machine's builds.
  With CHGTOL 1e-18 and TRTOL 1 it converges (within 0.010 cent on omarchy); the tests use these, with omarchy's figures only.
- Two slips of my own, caught by measurement: the step's residual interpolated across its jump (-59 dB spurs), and a 32-tap step that fell 1 dB at 20 kHz.

**Stopped (stop rule): the core with its buffer and cascode**, the current drawn at the cascode's source where the converter connects.
Its operating point would not converge offline in four attempts, one past the limit; reverted, the source kept as evidence.
Q1's and Q5's gate charge on the ramp is about a cent each, so the converters, keyboard, shapers, PW, PITCH, scales and MASTER TUNE were not started.
The untried next step: start that network from the reset's steady state and the cascode's square law, without an operating point.

**Cost, preliminary and outside the lock**: the exclusive timing lock was unreachable for over an hour, held shared by another project's lab processes.
One core costs 0.006 to 0.060 us a sample at a load of 4.3 (a tenth of D114's 0.6 us at most), its worst block's CPU time at most 38 us of 5333.
The locked run (`scripts/realtime/bench_vco_core.sh`) was still queued when I stopped it at the owner's pause; the whole path's cost is unmeasured.

**Listening**: https://[tailnet-host-redacted]:8443/rt-vco-hi-2.html has the ramp node at C-1 and C-4 at 8' and C-4 at 4', model beside ngspice, both made on omarchy.
I checked it from the Mac over the tailnet (every file 200, hashes equal) with the name pinned to [tailnet-ip-redacted].
The name itself resolves to the Funnel relay of the host's other app on port 443, where 8443 does not answer: the lead may want to look at that.

**Checks**: fmt and workspace clippy with `-D warnings` pass; the vco_core tests pass with ngspice required (release).
I stopped the required debug run (`REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast`) at the owner's pause (daw-v3-a3, 01:15): 46 tests in eight binaries had passed and `hi_rev1_ac` was running; no full pass is claimed (`rt-vco-hi-2/workspace-debug-interrupted.txt`).

**For the lead**: a record that D116's method holds for both cores, with the CHGTOL rule for every reference with floating nodes.
For plugin-kit: `BjtP` lacks ngspice's substrate GMIN. For the circuit-plugin skill: converge a reference in its own tolerances (CHGTOL, the longest step) before guarding a model to it, and compare runs from one machine only.
Commits: 5a87601, ab6f83e, 3c01d70, 2553598, acd3ee6, b0dec33, b1c83fc, 2ab25bf, 6802370, 7d44f23, 63f27a3, 0fb1290, 6681f65, and this report.

## Continuation, 2026-11-09 (the lead: rerun, the core with its cascode, the pitch path, the GMIN proposal)

**The core with its buffer and cascode holds**, started from the reset network's steady cycle (the buffer's and cascode's nodes from their square laws, no operating point): it settled at the first try.
Against ngspice, VCO 1 within 0.0077 cent and VCO 2 within 0.0069 at C-1 to C-4 at every scale; reset within 0.029 mV and 0.22 ns; harmonics within 0.0157 and 0.0037 dB.
**The exponential converters** (`hi::vco_expo`, an offline DC solve with the null op-amp's DC macromodel) are within 0.00002 cent of ngspice's sweeps at every scale; in real time a bicubic table of the pair's law is within 0.0008 cent of that solve (built in 0.09 s a scale).
**The keyboard's held CV** (`hi::keyboard`, the output network into both ladders in closed form) is within 52 nV and 0.00012 cent of ngspice's keyboard section at seven keys.
**MASTER TUNE** (the `exp_control` bus with both converters' base currents) and **PITCH** (a shift of `exp_control`) are within 0.0027 cent.
Each has a test with ngspice required and a guard a little above its figure (`vco_core`, `vco_expo`, `keyboard_cv`, `pitch_controls`).
SECTION_LINE

**Shortfalls, recorded with ceilings.** Portamento's time constant (one first-order step) is 45 % short at portamento 0 and 3.8 to 13 % long above it: J23's gate network (R31 and C7) and the hold logic are left out.
Decomposed, the whole section's small residual is two effects of about 0.2 cent that cancel: the buffer's real load (C1 or C12 and the shapers) shortens VCO 2's period by 0.21 cent, and the converter in circuit lengthens it by about 0.24. Neither is in the model yet: the next step puts the buffer's load into the core's network and finds the converter's effect.
Not done: the trigger, the hold after release, the waveshapers and PW. ngspice needed ABSTOL 1e-14 for whole sections and its defaults for the keyboard (tighter, it stopped at resets and key edges).

**Cost.** COST_LINE

**Listening**: the same page now also has the pitch path from its CV beside ngspice's whole sections at steady state (+0.015 and +0.032 cent), verified from the Mac over the tailnet as before.
**Checks.** CHECKS_LINE

**For plugin-kit (proposal for a kit worker): ngspice's substrate GMIN in the transistor.**
What the kit lacks: ngspice 47 gives every BJT a GMIN (1e-12 S) from its substrate node to its internal collector if vertical (the default for NPN) or its internal base if lateral (the default for PNP), `bjtsetup.c` lines 40 to 45 and 521 to 525 and `bjtload.c`'s `gdsub`; with no substrate terminal the substrate is ground. `dev::BjtP` has GMIN across both junctions but not this, and `net.rs` adds none.
Its effect: nodes held only by junction currents (a latch's floating nodes, a sample-and-hold) decay differently. In the MS-20's VCO reset those 8 to 15 pA moved the threshold 9 mV and the pitch 2.7 cents at 2 uA; with them, within 0.0067 cent.
The fix: in the network builder, a GMIN conductance from ground (or the substrate terminal, when one is given) to the internal collector of an NPN and the internal base of a PNP, following SUBS when the card gives it; a test of a floating node discharged by junction currents against ngspice; every user's renders rechecked (the TR-808 and the sibling plug-ins on the kit).
Commits since the first part: 3621544, 1892f8c, 458e203, cd88f65, e8655af, a959c68, 769434c, 2c69fb1, df85ce0, 103c3b0, and this continuation.
