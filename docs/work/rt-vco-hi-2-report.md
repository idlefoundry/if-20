# rt-vco-hi-2: the VCO cores with the reset as an event

**Step 1 holds, and VCO 2's core is done the same way; the rest of the pitch path stopped at the core's cascode.**
`ms20::hi::vco_core` runs each core's ramp in closed form at the converter's current over an effective capacitance.
It finds the threshold's crossing within the sample and resets at once to the end state a prepared map gives, the jump band-limited at 48 kHz by a 64-tap windowed-sinc step at its instant (no oversampling, 32 samples of latency).
The map (`CoreMap`, 34 entries from 0.1 to 400 uA) comes from `ms20::hi::vco_prep`, an offline variable-step Gear 2 solve of exactly the network `vco_reset::parts` reads, run to its steady cycle at each current.
It takes about 1.0 s a section on eight threads, once a process; nothing of it runs while playing.

**Against ngspice on the Linux workstation**, at the currents of C-1 to C-4 at every scale (VCO 1 32.7 to 2093 Hz, VCO 2 65.4 to 4186 Hz):
- Pitch: within 0.0077 cent for VCO 1 and 0.0068 cent for VCO 2, by the resets and by the output (the brief: 0.1 cent).
- The reset: threshold within 0.029 mV, top within 0.0094 mV, 10 to 90 % rise within 0.22 ns.
- Harmonics 1 to 20 below 20 kHz: within 0.0157 dB (VCO 1) and 0.0036 dB (VCO 2); the largest alias below 20 kHz at 3954 Hz is -133.1 dB (the CA-72: -70 dB).
Each figure has a test and a ceiling a little above it (`crates/ms20/tests/vco_core.rs`; tables in `docs/realtime/fidelity.md`).

**Causes found on the way, each by one experiment with a mechanism.**
- ngspice gives every BJT a GMIN from its substrate to the internal collector (NPN) or base (PNP); plugin-kit's `BjtP` has none.
  On the reset's floating nodes those picoamperes place the threshold: without them, 2.7 cents at 2 uA. The offline network adds them.
- The reference itself was not converged: with ngspice's default CHGTOL its period followed the longest step by 0.02 to 0.05 cent and differed between the Linux workstation's and the Windows machine's builds.
  With CHGTOL 1e-18 and TRTOL 1 it converges (within 0.010 cent on the Linux workstation); the tests use these, with the Linux workstation's figures only.
- Two slips of my own, caught by measurement: the step's residual interpolated across its jump (-59 dB spurs), and a 32-tap step that fell 1 dB at 20 kHz.

**Stopped (stop rule): the core with its buffer and cascode**, the current drawn at the cascode's source where the converter connects.
Its operating point would not converge offline in four attempts, one past the limit; reverted, the source kept as evidence.
Q1's and Q5's gate charge on the ramp is about a cent each, so the converters, keyboard, shapers, PW, PITCH, scales and MASTER TUNE were not started.
The untried next step: start that network from the reset's steady state and the cascode's square law, without an operating point.

**Cost, preliminary and outside the lock**: the exclusive timing lock was unreachable for over an hour, held shared by another project's lab processes.
One core costs 0.006 to 0.060 us a sample at a load of 4.3 (a tenth of D114's 0.6 us at most), its worst block's CPU time at most 38 us of 5333.
The locked run (`scripts/realtime/bench_vco_core.sh`) was still queued when I stopped it at the owner's pause; the whole path's cost is unmeasured.

**Listening**: https://[local-host]:8443/rt-vco-hi-2.html has the ramp node at C-1 and C-4 at 8' and C-4 at 4', model beside ngspice, both made on the Linux workstation.
I checked it from the Mac over the local network (every file 200, hashes equal) with the name pinned to [local-ip].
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
**Each VCO's pitch from its CV** (the converter's table into the full core) against ngspice's whole section at steady state: 19 of 32 cases ran, the model 0.012 to 0.029 cent sharp for VCO 1 and 0.031 to 0.038 for VCO 2 (`vco_pitch`, provisional ceiling 0.05; the brief 0.1). The section references had to run 0.5 s first: C1 and C12 into the saw output's load take 0.1 s to settle.

**Shortfalls, recorded with ceilings.** Portamento's time constant (one first-order step) is 45 % short at portamento 0 and 3.8 to 13 % long above it: J23's gate network (R31 and C7) and the hold logic are left out.
Decomposed, the whole section's small residual is two effects of about 0.2 cent that cancel: the buffer's real load (C1 or C12 and the shapers) shortens VCO 2's period by 0.21 cent, and the converter in circuit lengthens it by about 0.24. Neither is in the model yet: the next step puts the buffer's load into the core's network and finds the converter's effect.
Not done: the trigger, the hold after release, the waveshapers and PW. ngspice needed ABSTOL 1e-14 for whole sections and its defaults for the keyboard (tighter, it stopped at resets and key edges).

**Cost, preliminary and outside the lock again**: the whole path (`pitch_cost`) costs 0.055 us a sample on a held C-3, 0.099 at the top C at 4' and 0.233 on a legato line with portamento (the CV moving every sample), its worst block's CPU time 70 us of 5333, within D114's 0.6 us. Neither locked bench ran: the core's waited its full 14,000 s, the path's 3.7 hours.

**Listening**: the same page now also has the pitch path from its CV beside ngspice's whole sections at steady state (+0.015 and +0.032 cent), verified from the Mac over the local network as before.
**Checks**: fmt and workspace clippy with `-D warnings` pass on the final tree; the new and changed tests (43 in seven binaries) pass in release with ngspice required.
The debug workspace run (of 4c3c2a6) had passed 73 tests in 19 binaries, none failed, when I stopped it with the rest; the current tree's full debug run has not been made.
**Why stopped**: from 04:40 other projects held most of the ngspice slots and the timing lock (the SY-1's reference runs, then from about 07:25 the TR-808's audition renders, two at once by 09:30, their workers bound to slot numbers with blocking locks), and plugin-kit's polling runner got no slot after about 07:30. The 13 section runs, the workspace run and both benches are stopped by exact PID; rerun with `REQUIRE_NGSPICE=1 cargo test --workspace --no-fail-fast` and the two bench scripts when the slots free. The lead may want to look at how those renders share the slots.

**For plugin-kit (proposal for a kit worker): ngspice's substrate GMIN in the transistor.**
What the kit lacks: ngspice 47 gives every BJT a GMIN (1e-12 S) from its substrate node to its internal collector if vertical (the default for NPN) or its internal base if lateral (the default for PNP), `bjtsetup.c` lines 40 to 45 and 521 to 525 and `bjtload.c`'s `gdsub`; with no substrate terminal the substrate is ground. `dev::BjtP` has GMIN across both junctions but not this, and `net.rs` adds none.
Its effect: nodes held only by junction currents (a latch's floating nodes, a sample-and-hold) decay differently. In the MS-20's VCO reset those 8 to 15 pA moved the threshold 9 mV and the pitch 2.7 cents at 2 uA; with them, within 0.0067 cent.
The fix: in the network builder, a GMIN conductance from ground (or the substrate terminal, when one is given) to the internal collector of an NPN and the internal base of a PNP, following SUBS when the card gives it; a test of a floating node discharged by junction currents against ngspice; every user's renders rechecked (the TR-808 and the sibling plug-ins on the kit).
Commits since the first part: 3621544, 1892f8c, 458e203, cd88f65, c85c35c, e8655af, 128cd11, a959c68, 769434c, 22b2a74, 2c69fb1, df85ce0, 949ecb3, 103c3b0, 983e309, and this continuation.

## Third part, 2026-11-09 (the lead: portamento and the hold, the two VCO 2 effects, the trigger, shapers and PW, the reruns, the listening page)

### Portamento and the hold logic

**The reference first.** The offline solve now runs the whole keyboard section at device level: key contacts are switches, the power-up is a pseudo-transient (the rails rise from zero over 10 ms, since IC13.b's Schmitt fold defeats source stepping), and the history restarts after each switch.
On the portamento bench (key 12, released, key 24 half a millisecond later) it agrees with ngspice 47 (Windows) to within 0.010 % in the time constant at portamento 0 and 0.0003 % at the middle and 10, every point within 0.02 mV (`docs/realtime/rt-vco-hi-2/portamento/`).
At portamento 0 ngspice needed `save` for only the written vectors (it ran out of memory at a million steps).

**What the hold logic does** (from that solve): IC13.a's output holds Q13 on through D_HOLD while no key is down; the edge detector (C21 into Q16, C19 into the Q15 and Q14 pair with C18) holds it after every step of the bus, legato or not, in one or two pulses; when Q13 lets go, J23's gate rises through R31 into C7 and the glide starts.
How long J23 is held depends on the interval, its direction and the history, at portamento 0.5:

| Change | J23 held for |
|---|---|
| Legato one semitone, up or down | 1.70 to 1.73 ms |
| Legato one octave down | 7.6 ms |
| Three octaves up from key 0 | 8.0 ms (from 0.2 ms after the change) |
| Legato three octaves down | 146 ms |
| A key from rest | 6.7 to 8.0 ms (two pulses, a gap of about 20 to 80 us between them) |

C6 also takes about 91 uV from J23's gate charge each time the gate swings down 8 V.

**Can it run on an audio grid at device level? No.** The whole keyboard on a fixed BDF2 grid (`Transient::fixed_step`, `MS20_FIXED_STEP` in `keyboard_play`) misses the gap between the two pulses at 48 kHz and moves glide starts by up to 51 us and the CV by up to 2 mV (about 2 cents); at 192 kHz the hold's edges are still 10 to 22 us off and the octave-up legato's hold starts 158 us late.
The errors do not shrink in proportion to the step: the logic's regenerative switches (Q15 and Q14, Q16's edge) need their times placed within the step, as EG2's events do.

**The gate network alone on the audio grid** (`hi::rt_net`, the offline device equations stepped by fixed BDF2 with no allocation; `examples/glide_check.rs`: R30, VR10, R31, C7, J23, C6 with IC5's bias, Q13 with R133, R134 and R132, its inputs IC4.a's output and Q13's base taken from the device solve), against ngspice after key 24:

| Portamento | Time constant | Glide start | Largest difference in C6 |
|---|---|---|---|
| 0 | -0.69 % (48 kHz), -0.29 % (96 kHz) | -0.018 % | 2.2 mV |
| 0.5 | +0.0001 % | +0.025 % | 0.079 mV |
| 1 | +0.0004 % | +0.026 % | 0.069 mV |

So at the middle and 10 the gate network on the audio grid meets the brief (times within 0.1 %) once the logic gives it Q13's base.
At portamento 0 it does not, and finer grids do not converge to ngspice (+0.38 % and 24 mV at 192 and 384 kHz): at each release IC4.a's output falls in about a microsecond while Q13 is still turning on, and in that race C6 loses 1.78 mV through J23 (nearly 2 cents). No audio-rate input reproduces a race of a microsecond; it has to be an event too.

**For the lead: the hold logic needs a decision.** It is not a fixed delay but a small state machine with memory (C18's 100 ms, C19's 2.2 ms, C7's 1 ms, C21's 68 us) and regenerative switches. I see two ways:
1. Events as logic, as EG2's (`hi::eg2_events`): each transistor's state, the flows between switches in closed form or prepared tables, each switch placed within the sample, the release race as a prepared charge. Faithful and cheap to run; a task of EG2's size to derive and validate (EG2's took 3600 lines).
2. A simpler stand-in, recorded as a shortfall: the hold as prepared delays by interval and direction, with the gate network on the audio grid. Cheaper to build, but it cannot reproduce the history (the 146 ms case after a long fall, or a change during a hold).
I recommend the first, as its own task. Until then the real-time path keeps its first-order step (`pitch.rs`) and its recorded ceilings.

### What the rest of the third part did (to 46ce47c; the run was cancelled at its time limit)

| Item | Figure | Commit |
|---|---|---|
| Offline keyboard at device level against ngspice, portamento 0, 0.5 and 1 | time constant within 0.010 %, every point within 0.02 mV | 2e479a2 |
| The gate network on the audio grid (`hi::rt_net`, fixed BDF2, Q13's base from the device solve) | 0.5 and 1: time constant within 0.0004 %, glide start within 0.026 %; 0: -0.69 % (48 kHz), does not converge to ngspice | 7964727 |
| The trigger in real time (`hi::trigger`) against the device-level keyboard | edges 3.5 to 5.5 us late (0.065 % of 8.48 ms), level within 23 uV | bd01678 |
| VCO 2 at the loaded boundary (C12, R61, IC6.a's bias) against the whole sections | within 0.0106 cent at all 16 cases (was +0.031 to +0.038) | 8e3db31, c9533e1 |
| The decomposition corrected | load +0.036 cent (ngspice and model within 0.0008), converter in circuit -0.004; the old split came from a deck with a floating node | c9533e1 |
| The legato line, device level against ngspice (Linux workstation) | hold releases within 0.5 to 5 us after C18's memory of the start decays, trigger edges within 0.24 us, CV within 0.06 mV by the end | c9533e1 |
| The hold after release (`PitchPath::release`) | freezes IC5's output; the release race at portamento 0 (up to 1.8 mV) left out | 04e2893 |
| Listening: the legato line, VCO 2's path at its loaded boundary (-0.005 cent) | published, verified from the Windows machine over the local network (every file 200, hashes equal) | c1a5238 |
| All 32 whole-section pitch cases | VCO 1 (core) +0.012 to +0.029 cent; VCO 2 (loaded) -0.0059 to +0.0106; 13 of them by hand on Windows | 46ce47c and this commit |

**Is the real-time path's portamento within the brief? No.** Only the offline device level is (times within 0.010 %).
`hi::pitch::PitchPath` still uses its first-order step (recorded ceilings, `portamento`), now with the hold after release.
`hi::rt_net` is not in the real-time path: it is the gate network on the audio grid, fed Q13's base from the offline device solve, so it is a check of the gate network, not a model of the hold logic.
Where it is fed that, it meets the brief at portamento 0.5 and 1 and fails it at 0 (the release race of about a microsecond).
It costs 1.03 us a sample with J23 held and 1.09 to 1.67 us gliding (`examples/glide_cost.rs`, 16 nodes solved dense, about 1.0 to 1.7 Newton iterations a sample, unpaced, outside the lock, load 6.6): by itself above D114's 0.6 us for the whole path. A real-time form would eliminate the linear nodes (as `hi::lin` does) and solve only J23's and Q13's controls, and it still needs the hold logic as events (the decision asked of the lead above).

**Unfinished**: the hold logic in real time (awaiting the lead's decision); the waveshapers and PW; VCO 1's load (C1, R13, the comparator, the diode triangle shaper); the trigger's test against ngspice and the debug workspace run, both stopped at the run's time limit while waiting for a slot (the SY-1's two reference runs held all four from about 09:00); both paced benches, queued for the exclusive lock and stopped with the run.

**The trigger against ngspice** (`trigger`, release, ngspice required, Linux workstation): edges within 5.43 us of ngspice's whole keyboard section (0.064 % of the 8.48 ms delay), the early edge after a re-press with C17 unsettled included; level within 0.023 mV. Ceilings 7 us and 1 mV (`docs/realtime/rt-vco-hi-2/linux-trigger.txt`).

### The waveshapers and PW (fourth part, 2026-11-09)

`hi::shapers`: each VCO's buffer (its JFET follower, saturated, solved by Newton's method each sample, never capped in these runs), the AC-coupled saw (C1 or C12 as one slow state), VCO 1's diode triangle shaper and each pulse comparator (its macromodel's internal node in closed form: a log-cosh while the input stage is linear, its slew at 1 V/us, its clamps).
All are shaped from the core's ideal ramp at its undelayed instant and delayed with the core's output; each reset's jump is band-limited by its own step (`Blep`) and each change of slope by a band-limited ramp (`Blamp`, new, from the same table).

References: the whole sections in ngspice 47 on the Windows machine, measured after 1 s (`docs/realtime/rt-vco-hi-2/shapers/`): at 0.5 s, as the pitch test measures, C1's and C12's coupling still moved the saw's mean by 35 to 93 mV/s (6 to 11 mV off), enough to move the pulses' edges by tens of microseconds. Figures (`round3-point-samples-and-ramps.txt`, harmonics 1 to 20 below 20 kHz within 60 dB of each waveform's largest; the brief: 0.05 dB):

| Waveform | C-1 | C-3 | C-4 |
|---|---|---|---|
| VCO 1 saw | 0.0016 dB | 0.0055 dB | 0.0152 dB |
| VCO 2 saw | 0.0014 dB | 0.0028 dB | 0.0032 dB |
| VCO 1 triangle | 0.12 dB | 7.3 dB | 14.7 dB |
| VCO 1 pulse, PW 0 | 0.13 dB | 4.7 dB (odd harmonics within about 0.1 dB) | 13.5 dB |
| VCO 1 pulse, PW 0.5 | | 7.2 dB | |
| VCO 2 pulse (narrow) | 0.65 dB (fundamental within 0.005 dB) | 20.5 dB | 0.91 dB |

PW 1.0 gives no pulse in either (the reference is above the saw's peak).

**The saws meet the brief at every pitch and are guarded** (`shapers`, 0.02 dB; its references are run through the lab on the Linux workstation and have not run yet: every slot was held by the SY-1's reference runs).
**The triangle and the pulses do not, above C-1.** Two causes, both measured:
1. At each reset the saw sweeps through zero in about 1.5 us; IC2.b, slewing at 1 V/us, makes a glitch in the triangle of about 1 V for 2 us (1.71 to 2.12 V us a reset, varying with pitch), as large as the triangle's own 9th harmonic at C-3. The static table has no such glitch.
2. Each comparator takes the reset as the ideal ramp's jump at its area-equivalent instant; the real ramp crosses each threshold during its 1 to 2 us rise. A microsecond is a tenth of VCO 2's 50 us narrow pulse at C-3, and moves a near-square's small even harmonics (VCO 1's at -41 dB) by decibels.
Both need the reset's real waveform per current in the core's map (the ramp from the ideal jump to the event's end on a few tens of points, interpolated by current like the rest), driving the comparators' inputs and a small device-level solve of the triangle shaper through the reset. That is the next step; until then the triangle and pulses are a recorded shortfall, printed by `shapers` and not yet guarded.
The near-square's even harmonics are set by how far its duty is from a half (0.3 % at C-3), so a 0.05 dB figure on them asks for its edges within a few nanoseconds; the lead may want the brief's harmonic figure stated against the fundamental for such small harmonics.

Bugs found on the way (each fixed and committed): the comparator returned Simpson's integral as its average; a sample's average is half a sample late and rolls off 0.6 dB at 10 kHz; C12's charge was taken 32 samples late (17 mV, 42 us on VCO 2's pulse at C-1).
Commits: 95e54d9, bd83092, 7de750d, 0e18c1c, b092c4c.

**The shapers, continued** (`round5-reset-waveform.txt`): the core's map now records each reset's real waveform (2 us before to 3 us after the ideal jump, 41 points, by current), and the comparators follow it through each reset. With a release bug fixed (a comparator node released at the instant its input crossed zero stayed clamped, so its edges depended on where sample boundaries fell), the pulses now are:

| Pulse | C-1 | C-3 | C-4 |
|---|---|---|---|
| VCO 1, PW 0 | 0.11 dB | 0.18 dB | 0.17 dB |
| VCO 1, PW 0.5 | | 0.16 dB | |
| VCO 2 (narrow) | 1.79 dB at its 19th harmonic, the spectrum's null (-41.7 dB); harmonics 1 to 18 within 0.26 dB, 1 to 12 within 0.017 | 0.22 dB | 0.09 dB |

Each fundamental is within 0.003 dB (VCO 1) and 0.09 dB (VCO 2). Not yet within the brief's 0.05 dB at the upper harmonics; what remains is a fraction of a microsecond on each edge. The triangle is still limited by the reset glitch (7.3 and 14.7 dB at C-3 and C-4): the next step is a device-level solve of the triangle shaper through the recorded reset waveform, prepared per current like the map.
Unit tests added: `Blamp` keeps a trapezoid's area at every phase; a split piece of the comparator is the same piece; the band-limited pulse keeps its mean (against 16 times the rate). Commit a4ccb3b.

**The triangle's reset glitch** (`round7-saw-mean-start.txt`): prepared per map entry by stepping the device-level triangle shaper (D2, D3, IC2.b, R5 to R9) at 10 ns through the recorded reset waveform, added at each reset as a band-limited pulse of its area (2.1 V us, as ngspice's at C-1). With the coupling capacitor started where the saw's mean over the ideal sawtooth is zero (one fixed-point step had left the saw 0.5 V high in the glitch's preparation), the figures are:

| Waveform | C-1 | C-3 | C-4 |
|---|---|---|---|
| VCO 1 saw | 0.0016 dB | 0.0055 dB | 0.0152 dB |
| VCO 2 saw | 0.0014 dB | 0.0028 dB | 0.0032 dB |
| VCO 1 triangle | **0.049 dB** | 1.18 dB | 2.79 dB (at its small 7th harmonic) |
| VCO 1 pulse, PW 0 | 0.11 dB | 0.17 dB | 0.17 dB |
| VCO 1 pulse, PW 0.5 | | 0.17 dB | |
| VCO 2 pulse | 1.83 dB at its spectral null (1 to 18 within 0.26 dB) | 0.22 dB | 0.09 dB |

So the saws everywhere and the triangle at C-1 are within the brief's 0.05 dB; the pulses are within a few tenths of a decibel; the triangle above C-1 is not yet (the glitch's area is the same at every current here, while ngspice's falls from 2.1 to about 1.7 V us between C-1 and C-4, and IC2.b's own dynamics at the kink are left out).

**Cost: over budget.** Unpaced, outside the lock (`cost-unlocked.txt`): one VCO's core and shapers cost 0.20 us a sample at C-1, 0.34 at C-3 and 0.67 at C-4 (VCO 1), 1.36 us for VCO 2 at 4.2 kHz; the core alone 0.004 to 0.023. Most of it scales with resets: the comparators' 41 pieces through each reset window, dozens of band-limited kinks of 64 taps each where the input stage is linear, two follower solves a reset. With both VCOs this is well beyond D114's 0.6 us for the whole path; making it fit (the comparator's input linear in the window between grid points could be advanced in closed form across the whole window, the curvature's kinks merged into one or two where they fall within a sample, the follower's inverse cached while C1 hardly moves) is the next step after fidelity, and has to be measured under the lock.
Commits: 6d523d5, 34b69bf.

**Cost, cheaper** (`cost-unlocked-2.txt`, same figures as above, `round9-cheaper.txt`): the per-sample follower now starts from a predictor and takes one or two Newton steps, and each sample's comparator curvature goes in as two kinks a sign keeping its first three moments (one kink at the centroid lost 0.6 dB on the pulses). One VCO's core and shapers: 0.15 us a sample at C-1, 0.24 at C-3, 0.48 at C-4 (VCO 1), 0.79 for VCO 2 at 4.2 kHz, unpaced at a load of 8.2. Still beyond D114's 0.6 us for the path with both VCOs at high pitch; measured without the lock. What is left per sample: the comparator's own work (its switching point, the reset windows' 41 pieces) and the triangle's kink search; the next saving is to advance the comparator across a whole reset window in one closed form while it is clamped.

**Listening**: https://[local-host]:8443/rt-vco-hi-2.html now has the waveshapers beside ngspice (VCO 1's saw, triangle at C-1 and C-3, pulse; VCO 2's narrow pulse), each labelled with its measured distance, and the triangle and pulses marked as not yet within the brief. Verified from the Windows machine over the local network (every file 200, hashes equal). Commits a639a27, 9492d85.

**The reruns**: the first debug workspace run of this part (7de750d) failed two tests for want of space: the temporary volume's quota was full, partly from that run's own EG2 work directories (`os error 122` in `eg2_events` and `eg2_hybrid`). I stopped it by exact PID, removed only the three directories it had made, and restarted it with `TMPDIR` and `MS20_EG2_EVENTS` under `~/.cache` (the lead may want the brief to say so). It is running; slots were held by the SY-1's reference run, one process holding all four for over 90 minutes.

**The reruns, so far.** The debug workspace run at 329984b with temporary files under `~/.cache`: 252 passed in 47 binaries, none failed, one ignored; only the shapers test is missing, which I stopped so its references could run in parallel (`shapers` then passed in release on the Linux workstation, `docs/realtime/rt-vco-hi-2/shapers/linux-shapers-test.txt`). It made the 13 missing whole-section references on the Linux workstation: all 32 pitch cases now agree (VCO 1 within 0.0286 cent, VCO 2 within 0.0113; `sections-32/linux-pitch-all-32.txt`; the Windows hand runs agreed with them to 0.0006 cent). A second full debug run at the final head is running; the paced benches follow it.
**The shapers test**: six cases guarded on the Linux workstation (saws 0.02 dB; triangle and pulses at ceilings a little above their figures, a recorded shortfall where above 0.05 dB). VCO 1 at C-3 with PW 0 is left out: ngspice 47 on the Linux workstation (KLU) stops at 0.682 s with a timestep too small at Q5 in that deck, twice; on Windows (SPARSE) it ran. I did not change the reference's solver to make it run.
**The whole path with the shapers** (`PitchPath::with_shapers`, `pitch_cost`'s `-shapers` cases): preliminary and unpaced, 0.89 to 2.03 us a sample with both VCOs: beyond D114's 0.6 us. The locked bench measures it with the rest.
Commits since the report's last entry: 5a9de98, cd982d6, f9f0cb8, 84a98c5, fdb7ac2, dc1a53c.

**The reruns, done.** The full debug workspace run at dc1a53c, ngspice required, temporary files under `~/.cache`: 253 passed in 48 binaries, none failed, one ignored (`docs/realtime/rt-vco-hi-2/workspace-debug-dc1a53c.txt`). Both paced benches under the exclusive lock at 47192a4 (`docs/realtime/cost.md`, "Locked, paced"): one core 0.009 to 0.092 us a sample; the pitch path without the shapers 0.058 to 0.34 us, within D114's 0.6 us at every case; **with both VCOs' shapers 0.57 to 1.64 us, over it**; worst blocks at most 705 us of CPU (13 % of the period); no allocations. The first locked pitch bench found the shapers allocating at every reset (the triangle glitch's lookup built a vector); fixed in 47192a4 before the bench that is recorded. The core's bench waited its 30 minutes for the lock once (the SY-1's sessions held it) and ran at the second try. `BENCH_WAIT` now bounds that wait.

**Where this part ends.**
- Done and guarded: portamento at device level offline (within 0.010 % of ngspice); the trigger (within 5.43 us, `trigger`); the hold after release (`PitchPath::release`); VCO 2 at its loaded boundary (all 32 cases on the Linux workstation within 0.0113 cent, VCO 1 within 0.0286, `vco_pitch`); the saws (within 0.0152 dB, `shapers`); VCO 1's triangle at C-1 (0.049 dB).
- Recorded shortfalls, guarded at ceilings: the triangle above C-1 (1.18 and 2.75 dB), the pulses (0.09 to 0.19 dB, 1.83 dB at VCO 2's spectral null), the real-time portamento (first-order, ceilings in `portamento`).
- Not done: the hold logic in real time (the lead's decision, above); the shapers within the cost (the path with them is 0.57 to 1.64 us a sample, against 0.6); VCO 1's load in its core's map.
Commits since the last entry: 1ce15c0, 589e289, e5f3d2b, 47192a4, and this one.
