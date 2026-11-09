# The VCO cores with the reset as an event (rt-vco-hi-2), 2026-11-08

Branch `w/rt-vco-hi-2`, from `w/rt-vco-hi` at `b4b8651`. Every file and figure here was made on
omarchy (ngspice 47 through `plugin-kit-spice` or `scripts/ngspice.sh`); no other machine ran
anything.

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
  band-limited at the output rate by a 32-tap Kaiser-windowed sinc step placed at its instant
  (latency 16 samples).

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

## The band-limiting

At 3954 Hz (the CA-72's case) the largest alias below 20 kHz is -114.7 dB below the fundamental;
the CA-72's oscillator gives -70 dB with its polyBLEP at four times and a half-band decimator.
The first version interpolated the step's residual across its jump at the instant and left a
floor of -59 dB spurs; the table now holds the smooth step and the ideal step is subtracted
exactly.

## Not done

The core with its buffer (Q1 and R14) and cascode (R15 and Q5), the current drawn at the
cascode's source: the network is described (`vco_prep`'s first attempt, kept in the report), but
its start would not converge (the cascode near its pinch-off, then the latched reset); four
attempts, past the stop rule, reverted. Q1's and Q5's gate capacitances are on the ramp (about a
cent each), so the full pitch path needs them in the map. The converters, the keyboard, the
waveshapers, PW, PITCH, the scales and MASTER TUNE were not started.
