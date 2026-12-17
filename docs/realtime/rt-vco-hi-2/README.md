# The VCO cores with the reset as an event (rt-vco-hi-2), 2026-11-08

Branch `w/rt-vco-hi-2`, from `w/rt-vco-hi` at `b4b8651`. The guarded figures are the Linux workstation's
(ngspice 47 through `plugin-kit-spice`: `linux-pitch-and-reset.txt`, `linux-vco-core-release.txt`,
the study's `Linux workstation` rows). While the Linux workstation's four slots were held by another project's runs,
`examples/vco_core_decks.rs`'s decks ran by hand on the Windows machine (ngspice 47 at
`C:\Spice64`): `windows-*.txt` and the study's `windows` rows; they found the reference's
dependence on its longest step and are not the guards. The scripts here (`compare.py`,
`harm2.py`, `period.py`, `conv2.py`) read those runs from the worker's scratch
(`~/.cache/ms20-rt-vco-hi-2`).

## What was built

- `ms20::hi::vco_prep`: the offline solve of a core's reset network, exactly the parts
  `vco_reset::parts` reads (VCO 1: Q2, Q3, Q4, D4, R16, R17, C2 and the declared 10 ohm ESR; VCO 2:
  Q11, Q10, Q9, D7, R57, R58, C11 and its ESR), the current ideal and drawn from the ramp. Node
  voltages, Newton's method with SPICE's junction limiting, the variable-step second-order Gear
  rule, the step from the local truncation error, a failed step retried at a quarter. Each current
  runs from rest until two successive periods agree within 1e-9 (16 cycles at most). Never run
  while playing.
- `ms20::hi::vco_core`: the prepared map (`CoreMap`, 34 entries from 0.1 to 400 uA, three an
  octave, made once a process in about 1.0 s on eight threads) and the real-time core (`Core`).
  Between resets the ramp falls at `i / c` in closed form; the threshold's crossing is found within
  the sample; the reset is an event whose duration and end state come from the map; its jump is
  band-limited at the output rate by a 64-tap Kaiser-windowed sinc step placed at its instant
  (latency 32 samples).

## The cause of the first mismatch: ngspice's substrate GMIN

The first offline solve put the threshold 9 mV low at 2 uA (2.7 cents long) and 0.2 mV low at
80 uA (0.055 cent), with the top within 0.01 mV and the floating nodes (Q3's base, Q4's base)
agreeing to 0.1 mV just after the reset and drifting apart over the ramp. ngspice 47 gives every
BJT a GMIN conductance from its substrate node (ground, the decks give none) to the internal
collector of a vertical NPN or the internal base of a lateral PNP, its defaults
(`bjtsetup.c` lines 40 to 45 and 521 to 525, `bjtload.c` `gdsub`). On these floating nodes that is
8 to 15 pA, and their decay sets the threshold. plugin-kit's transistor (`BjtP`) has no such
path: the offline network adds it. **For plugin-kit:** its BJT lacks ngspice's substrate GMIN;
anything that leaves a node to junction currents alone will differ the same way.

## Convergence (`ngspice-convergence.txt`)

| Run | 2 uA period | 80 uA period |
|---|---|---|
| ngspice, RELTOL 1e-3, step 100 ns | 1.8507148e-2 s | |
| ngspice, RELTOL 1e-5 | 1.8498332e-2 s | |
| ngspice, RELTOL 1e-6 | 1.8498244e-2 s | 4.6551682e-4 s |
| ngspice, RELTOL 1e-6, CHGTOL 1e-18, TRTOL 1 | 1.8498223e-2 s | 4.6551661e-4 s |
| offline solve, the default tolerance | | 4.6551140e-4 s |
| offline solve, a tenth (the map's) | 1.8498151e-2 s | 4.6551484e-4 s |
| offline solve, a hundredth | | 4.6551602e-4 s |

The map's tolerance leaves the period 0.0067 cent short at both currents (-3.9e-6 and -3.8e-6
relative). Threshold within 0.02 mV, top within 0.003 mV, the reset's 10 to 90 % rise within
0.1 ns (1.2704 against 1.2703 us at 2 uA, 1.2758 against 1.2758 at 80 uA).

## The reference's longest step (`reference-step-study.txt`)

With ngspice's default CHGTOL (1e-14 C) the period followed the longest step (a 2000th against a
20,000th of the period moved it 0.013 to 0.026 cent on Windows) and the Linux workstation's and the Windows
machine's builds differed by 0.035 cent with the same deck. With CHGTOL 1e-18 and TRTOL 1 a 2000th,
a 20,000th and a 200,000th agree within 0.004 cent on Windows, and a 2000th and a 20,000th within
0.010 cent on the Linux workstation; the two machines' converged references still differ by 0.016 cent. The
tests use these options at a 2000th.

## The band-limiting

At 3954 Hz (the CA-72's case) the largest alias below 20 kHz is -133.1 dB below the fundamental
(64 taps, cutoff 0.49 of the rate, Kaiser beta 10, latency 32 samples); the CA-72's oscillator
gives -70 dB with its polyBLEP at four times and a half-band decimator. The first version
interpolated the step's residual across its jump at the instant and left a floor of -59 dB spurs;
the table now holds the smooth step and the ideal step is subtracted exactly. A 32-tap step at
cutoff 0.45 gave -114.7 dB but fell 0.18 dB at 18.8 kHz and 1.04 dB at 19.9 kHz.

## Not done

The core with its buffer (Q1 and R14) and cascode (R15 and Q5), the current drawn at the
cascode's source: its operating point would not converge in the offline solve (Newton cycling at
the cascode's pinch-off, then a 7.5 V forward junction from the start's guesses, then the reset's
latched state); four attempts, one past the stop rule, reverted. The fullest attempt's source is
`vco_prep-core-attempt.rs.txt` (not compiled): the boundary (`Boundary::Core`), JFET limiting,
GMIN stepping and ngspice's junction start. A start from the reset network's steady state with
the cascode's square-law voltages, without an operating point, is the untried next step. Q1's and Q5's gate capacitances are on the ramp (about a
cent each), so the full pitch path needs them in the map. The converters, the keyboard, the
waveshapers, PW, PITCH, the scales and MASTER TUNE were not started.

## Continued, 2026-11-09

All on the Linux workstation unless named. `linux-core-with-buffer-and-cascode.txt`: the core with its buffer
and cascode (started from the reset's steady cycle, no operating point) against ngspice.
`linux-converters.txt`: the converters' DC sweeps. `linux-keyboard-cv.txt`,
`linux-master-tune-and-pitch.txt`, `linux-portamento.txt`: the keyboard, the bus and PITCH,
portamento's recorded shortfall. `linux-section-steady.txt`: three whole sections and one without
its converter, run by hand for 0.6 s (the decomposition into the buffer's load, -0.21 cent, and the
converter in circuit, about +0.24). `linux-sections-partial.txt`: the 19 of 32 steady section
cases the test completed before the slots were taken. `cost-unlocked-2026-11-08.csv` is the core's
only cost run; the whole path's preliminary figures are in `cost.md`. `vco_prep-core-attempt.rs.txt`
is the first part's failed attempt, kept.
