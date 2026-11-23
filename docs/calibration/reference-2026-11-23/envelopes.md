# Envelopes (EG1, EG2) and the VCA: session 2026-11-23

From the K-2 MK II takes of 2026-11-23: blocks `eg` (EG-AR-00 to -10, EG2-decay-00 to -10, EG2-hold-00 to -10,
EG1-delay-01 to -10), `VCA-sus-00` to `-10`, `EG-AR-05-end`, `KBD-hold`, and the loading check `takes/meter/K-load.wav`.
Every number below comes from `results.json`, written by `eg_analysis.py` (re-run:
`/tmp/ms20ui/venv/bin/python eg_analysis.py`, then `make_tables.py` prints the tables). No take in this area has a
correction row; each stage's only file is the one used.

## How it was measured

- **Volts.** The ES-6 inputs are converted with `es6-cal.json`. Levels are what the ES-6 reads, so they are
  **loaded**. The loading check (`K-load.wav`, MIDI 60 held for 300 s, EG2 SUSTAIN 10) reads EG2 OUT at
  5.0133 V before the lead was pulled (5–72 s), 0 V while it was out (72–116 s) and 5.0135 V after it went back
  (116–298 s). The meter read 5.05 V open. So the **unloaded** EG2 level is the reading × 1.0074. EG1 was not
  checked; its unloaded value is the same factor only if its output resistance matches EG2's.
- **Time zero** for each event is its KBD TRIG edge (ES-6 B1). The K-2's KBD TRIG rests at 5.11 V and goes to
  0 V while a key is down. MIDI-to-gate latency varied from 7.6 to 24.7 ms across these takes, so nominal
  program times would add up to 17 ms of scatter.
- **Conventions as in 2026-11-06.** The attack is timed 10–90 % and to 63 % of the swing from rest to the full
  level. The full level is EG-AR-00's held level: EG1 4.882 V, EG2 5.010 V. Decay and release are timed 90–10 %
  and to 63 % (63 % of the way down). The exponential fits give a time constant (τ) and the rms residual in % of
  the swing.
- The MG FREQUENCY and MG WAVE knobs moved with the EG marks in EG-AR and EG2-decay (MG amounts 0). The MG is not
  analysed here.

## 1. Times at every mark

### EG1 (EG-AR-mm; DELAY from EG1-delay-mm)

| mark | attack 10-90 | attack to 63 % | attack τ | release 90-10 | release to 63 % | release τ | release delay to 2 % | DELAY (excess over mark 0) |
|---|---|---|---|---|---|---|---|---|
| 0 | 2.66 ms | 1.48 ms | 1.67 ms | 18.65 ms | 12.05 ms | 8.80 ms | 2.33 ms | 0 (ref.) |
| 1 | 0.228 s | 0.103 s | 99.8 ms | 0.246 s | 0.121 s | 0.111 s | 5.18 ms | 0.114 s |
| 2 | 0.808 s | 0.364 s | 0.356 s | 0.810 s | 0.388 s | 0.366 s | 12.15 ms | 0.368 s |
| 3 | 1.299 s | 0.586 s | 0.574 s | 1.392 s | 0.662 s | 0.629 s | 19.23 ms | 0.598 s |
| 4 | 1.826 s | 0.824 s | 0.807 s | 1.863 s | 0.883 s | 0.841 s | 25.00 ms | 0.824 s |
| 5 | 2.093 s | 0.944 s | 0.926 s | 2.121 s | 1.005 s | 0.958 s | 28.14 ms | 0.955 s |
| 6 | 2.458 s | 1.108 s | 1.087 s | 2.570 s | 1.216 s | 1.161 s | 33.71 ms | 1.136 s |
| 7 | 4.823 s | 2.171 s | 2.132 s | 5.111 s | 2.404 s | 2.307 s | 64.01 ms | 2.451 s |
| 8 | 8.498 s | 3.825 s | 3.758 s | 9.669 s | 4.537 s | 4.366 s | 0.119 s | 4.419 s |
| 9 | 12.003 s | 5.399 s | 5.305 s | 13.337 s | 6.224 s | 6.024 s | 0.164 s | 6.104 s |
| 10 | 13.511 s | 6.082 s | 5.982 s | 15.170 s | 7.078 s | 6.861 s | 0.187 s | 6.618 s |

**EG1's shapes:**

- **The attack (marks 1–10)** is an RC charge with no start delay: the exponential fit leaves 0.02–0.05 % rms. Its
  asymptote sits at 0.993 of the full level, and the last 0.7 % creeps in more slowly.
- **The 20 s gate is short for the slowest marks.** At marks 8, 9 and 10, EG1 had reached only 99.2 %, 97.2 % and
  95.9 % of full when the gate closed. Those releases start from that lower level, which doesn't change their
  times.
- **The release** has a rounded start. The fit's start lags the gate by about 0.057 τ, and its maximum residual is
  1–3 %. After that the fall is exponential.
- **The attack at mark 0** is not a plain RC charge: the fit heads for 1.13 × full and leaves 0.7 % rms.
- **The release at mark 0** falls almost linearly for its first 40 %, then exponentially. The tail fit (50 % to
  5 %) gives τ = 7.82 ms with 0.23 % rms. The whole-fall fit gives 8.8 ms with 1.6 % rms.

**DELAY** is a pure wait. After the delay, EG1's attack is the mark-0 attack unchanged (10–90 % in 2.654 ms in every
EG1-delay take). At every mark the delay is 1.02–1.18 times EG1 ATTACK's τ at the same mark.

### EG2 (EG-AR-mm attack and release; EG2-decay-mm at SUSTAIN 0; EG2-hold-mm under a 0.1 s note)

| mark | attack 10-90 | attack to 63 % | attack τ (RC fit) | attack end V | decay 90-10 | decay to 63 % | decay τ | release 90-10 | release to 63 % | release τ | HOLD: EG2 off (50 %) after gate on |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 4.19 ms | 10.39 ms | 13.8 ms | 4.936 (peak) | 14.52 ms | 6.88 ms | 6.69 ms | 3.13 ms | 5.33 ms | 1.45 ms | 0.103 s |
| 1 | 99.3 ms | 77.8 ms | 0.212 s | 4.800 | 0.358 s | 0.151 s | 0.161 s | 0.368 s | 0.164 s | 0.166 s | 0.344 s |
| 2 | 0.339 s | 0.246 s | 0.668 s | 4.807 | 1.137 s | 0.481 s | 0.517 s | 1.152 s | 0.514 s | 0.521 s | 0.853 s |
| 3 | 0.573 s | 0.410 s | 1.105 s | (4.894) | 1.844 s | 0.778 s | 0.839 s | 1.989 s | 0.888 s | 0.901 s | 1.406 s |
| 4 | 0.782 s | 0.557 s | 1.484 s | 4.785 | 2.544 s | 1.068 s | 1.157 s | 2.680 s | 1.195 s | 1.214 s | 1.852 s |
| 5 | 0.919 s | 0.653 s | 1.735 s | 4.780 | 3.048 s | 1.279 s | 1.386 s | 3.185 s | 1.421 s | 1.444 s | 2.213 s |
| 6 | 1.065 s | 0.755 s | 1.997 s | 4.777 | 3.558 s | 1.491 s | 1.618 s | 3.760 s | 1.678 s | 1.705 s | 2.621 s |
| 7 | 2.007 s | 1.413 s | 3.666 s | 4.771 | 7.454 s | 3.098 s | 3.387 s | 7.554 s | 3.368 s | 3.426 s | 6.096 s |
| 8 | 3.738 s | 2.620 s | 6.701 s | 4.768 | 14.369 s | 5.943 s | 6.529 s | 13.482 s | 6.018 s | 6.117 s | 10.337 s |
| 9 | 5.404 s | 3.781 s | 9.594 s | 4.767 | 20.026 s | 8.256 s | 9.094 s | 19.130 s | 8.541 s | 8.680 s | > 11 s |
| 10 | 5.726 s | 4.007 s | 10.169 s | 4.766 | 21.855 s | 9.002 s | 9.915 s | 20.970 s | 9.505 s | 9.567 s | > 11 s |

**EG2's attack:**

- **EG2 starts 7.39 ms after the KBD TRIG edge.** Over the 125 mark-0 takes the median is 7.386 ms, with a range of
  7.383–7.390 ms. So it is a fixed latency inside the unit, not MIDI jitter. EG1 starts 0.08 ms after the same
  edge. The "to 63 %" column includes this latency; the 10–90 % column does not. The 2026-11-06 takes show the
  same gap: onsets 9.67 ms against EG1's 2.10 ms, a difference of 7.6 ms.
- **The attack is an RC charge toward about twice the full level** (2.0–2.3 × at marks 1–10, 3.2 × at mark 0),
  cut off at a threshold. The fit leaves 0.08–0.24 % rms; a straight line leaves 0.9–1.7 %.
- **The attack ends at 4.77–4.80 V** (ES-6 reading; 4.80–4.84 V unloaded). From there, DECAY 0 carries the level up
  to SUSTAIN 10's 5.010 V. On the trace this is a kink: the slope falls at marks 1–2 and jumps up at marks 4–10.
  Mark 3's value, in brackets, is unreliable, because the slopes before and after the kink are nearly equal there.
- **At mark 0 the attack overshoots the threshold** to a peak of 4.936 V at 12.5 ms. It dips 0.105 V, then settles
  up to 5.010 V with τ ≈ 73–78 ms (VCA-sus-10, EG-AR-00).

**EG2's decay and release:**

- **The decay at SUSTAIN 0** (EG2-decay) starts with a quick drop of about 6–8 % of its swing; the fit's start
  comes out at −0.06 to −0.08 τ. After that the fall is exponential, with 0.2 % rms.
- **The decay at marks 9 and 10** had not reached 5 % when the 25 s gate ended (0.31 and 0.38 V left). Their τ fit
  runs to the gate's end, and their 90–10 % times are measured directly.
- **The release** is exponential from the gate (0.06–0.3 % rms). At mark 0 it waits 3.80 ms after the TRIG edge
  (125 takes, 3.79–3.81 ms), then falls with τ = 1.353 ms (1.349–1.355 ms).

**HOLD** keeps EG2 at its plateau after the 0.1 s note. The table gives the time from gate on to EG2's fall
through 50 %. At marks 9 and 10, EG2 was still high when the 12 s take ended, so all the data says is "more than
11 s". With one gate length, the takes can't say whether HOLD counts from gate on or from gate off. At every mark
HOLD lasts about 2.3 times EG1's DELAY at the same mark (2.25–2.49 at marks 2–8; 3.0 at mark 1). EG1 ignores
HOLD: it falls 7.49 ms after gate off in every hold take.

### One law for every time knob

Each control's normalised time is (t(m) − t(0)) / (t(10) − t(0)).

| mark | EG1 attack 63 % | EG1 release τ | EG1 DELAY | EG2 attack 63 % | EG2 decay τ | EG2 release τ | median |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| 1 | 0.017 | 0.015 | 0.017 | 0.017 | 0.016 | 0.017 | 0.017 |
| 2 | 0.060 | 0.052 | 0.056 | 0.059 | 0.051 | 0.054 | 0.055 |
| 3 | 0.096 | 0.090 | 0.090 | 0.100 | 0.084 | 0.094 | 0.092 |
| 4 | 0.135 | 0.121 | 0.124 | 0.137 | 0.116 | 0.127 | 0.126 |
| 5 | 0.155 | 0.139 | 0.144 | 0.161 | 0.139 | 0.151 | 0.148 |
| 6 | 0.182 | 0.168 | 0.172 | 0.186 | 0.163 | 0.178 | 0.175 |
| 7 | 0.357 | 0.335 | 0.370 | 0.351 | 0.341 | 0.358 | 0.354 |
| 8 | 0.629 | 0.636 | 0.668 | 0.653 | 0.658 | 0.639 | 0.646 |
| 9 | 0.888 | 0.878 | 0.922 | 0.943 | 0.917 | 0.907 | 0.912 |
| 10 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |

The ratio from one mark to the next is the same for every control, within a few per cent. That includes HOLD
(marks 1–8). The ratios are:

| marks | 1→2 | 2→3 | 3→4 | 4→5 | 5→6 | 6→7 | 7→8 | 8→9 | 9→10 |
|---|---|---|---|---|---|---|---|---|---|
| ratio | 3.1–3.6 | 1.6–1.7 | 1.32–1.41 | 1.14–1.20 | 1.16–1.21 | 1.87–2.33 | 1.70–1.93 | 1.38–1.44 | 1.06–1.14 |

- **The law is not exponential in the mark.** A log-linear fit over marks 1–10 leaves 0.11 decades rms. The curve is
  shallow over marks 3–6 (about ×1.17 a mark) and steep over 6–8 (about ×1.9 a mark): an audio-type taper with
  its break between marks 6 and 7.
- **Every control has its own value at mark 0**, between 1.5 × 10⁻⁴ and 1.3 × 10⁻³ of its mark-10 time. That
  looks like a fixed resistance at each track's end, different for each circuit, not one constant added to every
  mark.

## 2. SUSTAIN law (VCA-sus-mm, gate held, ATTACK and DECAY 0)

| mark | EG2 V (ES-6) | EG2 V unloaded | of SUSTAIN 10 | of attack peak | DECAY-0 fall τ, ms | EG2 REV at rest V | EG2 REV in sustain V | REV slope during the decay |
|---|---|---|---|---|---|---|---|---|
| 0 | -0.0002 | -0.0002 | 0.000 | 0.000 | 6.6 | 0.004 | 0.004 | -1.084 |
| 1 | 0.2746 | 0.2766 | 0.055 | 0.056 | 13.3 | 0.299 | 0.001 | -0.594 |
| 2 | 0.8358 | 0.8420 | 0.167 | 0.169 | 22.7 | 0.902 | -0.006 | -0.401 |
| 3 | 1.4247 | 1.4352 | 0.284 | 0.288 | 30.1 | 1.534 | -0.012 | -0.341 |
| 4 | 1.9477 | 1.9621 | 0.389 | 0.394 | 34.7 | 2.095 | -0.018 | -0.321 |
| 5 | 2.4377 | 2.4557 | 0.486 | 0.494 | 37.5 | 2.622 | -0.024 | -0.318 |
| 6 | 2.9312 | 2.9529 | 0.585 | 0.593 | 38.3 | 3.151 | -0.030 | -0.325 |
| 7 | 3.4840 | 3.5097 | 0.695 | 0.705 | 37.5 | 3.744 | -0.036 | -0.343 |
| 8 | 4.0479 | 4.0777 | 0.808 | 0.820 | 33.7 | 4.350 | -0.043 | -0.380 |
| 9 | 4.6882 | 4.7228 | 0.935 | 0.949 | 17.8 | 5.037 | -0.050 | -0.457 |
| 10 | 5.0122 | 5.0492 | 1.000 | 1.015 | 73.0 (rises) | 5.386 | -0.053 | -0.519 |

The "of attack peak" column is against each take's own attack peak, 4.937–4.940 V.

- **SUSTAIN is nearly linear in the mark**, at about 0.52 V a mark. The marks sit off a straight line by up to
  0.15 V (mark 1 low at 0.27 V, mark 9 high at 4.69 V), which looks like the printed marks rather than the law.
- **The top is 5.012 V loaded, 5.049 V unloaded.** The manual gives 0–5 V. D35 says R169 at 4.3 kΩ gives 4.93 V in
  the drawn circuit.
- **At DECAY 0 the fall to the sustain level is slow, and its speed depends on SUSTAIN.** τ goes from 6.6 ms at
  mark 0 up to 38 ms at marks 5–7, then back down. That is the shape of a pot's output resistance in series with
  the decay path. A model where τ = τ0 + PC·x·((1 − x) + ρ), with x the sustain fraction, fits marks 0–8 to within
  0.6 ms. The fitted values are τ0 = 7.1 ms, PC = 92 ms and ρ = 0.165, where ρ is the top resistor over the pot.
  With the drawn C40 (6.8 µF) that would mean a pot of about 13.5 kΩ and a top resistor of about 2.2 kΩ; this is
  an inference from the fit, not a measurement of parts.
- **Marks 9 and 10 settle slowly as well.** Mark 9 undershoots by 0.04 V and recovers with τ ≈ 0.15 s. Mark 10 rises
  from the attack's peak with τ ≈ 73 ms. Marks 4–8 show a 1–11 mV slow creep up (τ 0.3–1.8 s).
- **Comparison with 2026-11-06:** at SUSTAIN 5 that session found "about 0.5 of the peak" (peak over held 1.95–2.00).
  Here it is 0.494 of the attack peak (peak over held 2.03).

## 3. The REV outputs

- **EG1 REV OUT = 4.876 V − 0.9986 × EG1 OUT** in every EG-AR take. The fit leaves 0.25 mV rms, and the slope varies
  only from −0.99852 to −0.99857. So EG1 REV rests at the full level (4.874 V) and reaches about 0 V when EG1 is
  full. It is not a plain inversion around 0 V.
- **EG2 REV OUT = −1.085 × EG2 OUT + 1.074 × SUSTAIN level.** In the VCA-sus takes the slope is −1.0849 to −1.0856
  during the attack and the release. At rest REV sits at 1.074–1.09 times the sustain voltage; during the sustain
  it reads about 0 V (−0.011 × the sustain level).
- **REV references the sustain level**, not ground. That explains why EG2 REV rested at 5.38 V in the EG takes
  (SUSTAIN 10), at 0.004 V in EG2-decay (SUSTAIN 0), and at 2.62 V in VCA-sus-05.
- **During the DECAY-0 fall the REV slope is only −0.32 to −0.59** against (EG2 − sustain) when SUSTAIN is above 0,
  but it is −1.084 at SUSTAIN 0. REV seems to read the sustain node itself, which the decay current pulls up
  through the pot's resistance. This fits the slow, SUSTAIN-dependent decay above.
- **Comparison with 2026-11-06:** those slopes were −1.003 and −1.08 to −1.09 (in converter units). Here they are
  −0.9986 and −1.085 in volts.

## 4. EG1 at mark 0 against 2026-11-06

Repeats here are the 156 takes with EG1 at 0/0/0 and a single note: every take of the eg, known, pw, mix and
fself blocks with such a note, plus CHK-open and CHK-open-end. The 2026-11-06 values come from `envelopes.json`
and `eg2_vs_circuit.json`.

| | 2026-11-06 (ENV-fast, 3 notes) | 2026-11-23 |
|---|---|---|
| EG1 attack 10–90 % | 2.646–2.667 ms | 2.654 ms (median of 156; 2.651–2.659) |
| EG1 onset | 2.10 ms after that session's zero | 0.08 ms after KBD TRIG |
| EG1 release delay | 3.65 ms (2 % down, that session's zero) | 2.33 ms in EG-AR-00 (2 % down, from KBD TRIG); 0.31–4.4 ms by gate history, see below |
| EG1 release τ | 8.11 ms | 7.81 ms tail (50→5 %; 7.79–7.83 ms over 156); 9.09 ms fitted from 2 % down |
| EG1 release to 63 % | 13.4 ms | 12.05 ms (EG-AR-00); 10.0–14.1 ms by gate history |
| EG2 attack 10–90 % | 4.21 ms | 4.19 ms |
| EG2 onset − EG1 onset | 7.57 ms | 7.31 ms |
| EG2 release delay, τ | 5.81 ms, 1.385 ms | 3.80 ms, 1.353 ms |

- **The times agree.** The attack 10–90 % values are within 0.3 %. The release τ comes out 2–4 % lower here, and the
  tail fit and the 2 %-down fit differ by more than that, because EG1's release at mark 0 is not exponential at
  the top.
- **The delays can't be compared directly.** The 2026-11-06 zero was not KBD TRIG. Going by the onsets, it fell
  about 2.0–2.3 ms before the TRIG edge.
- **A new finding: EG1's release start depends on the gate's history** (`mark0_repeats.stats` in `results.json`).
  - 0.1 s notes (all 11 EG2-hold takes): 0.31 ms after TRIG off.
  - 3–5 s notes: 2.27 ms median (2.14–2.43 ms).
  - 7.5–26 s notes: 2.48 ms median.
  - EG1-delay-01 to -06: 4.1–4.4 ms. EG1-delay-07: 3.6 ms. EG1-delay-08 to -10: 0.30–0.53 ms.

  The tail τ never moves (7.79–7.83 ms), and each condition repeats to ±0.02 ms. Something charged during the gate,
  probably the DELAY circuit's capacitor, sets how long the release takes to start.
- **The drawn circuit**, by the 2026-11-06 report, waits 9.3 ms and falls with τ = 3.7 ms. This K-2 waits 0.3–4.4 ms,
  falls almost linearly for its first 40 %, then has a 7.8 ms tail.

## 5. The VCA (VCA-sus-mm: ES-3 1 kHz sine into EXT SIGNAL IN, filters open, VOLUME 10)

The input level comes from the B2 timing copy: 0.5076 V peak, scaled by out 1's meter gain over out 3's. That
puts EXT SIGNAL IN at 0.5039 V peak. Amplitudes come from a 1 kHz lock-in over each window. The main output isn't
calibrated in volts, so gains are relative.

| mark | EG2 V | main 1 kHz amplitude, FS | gain rel. SUSTAIN 10, dB | gain / gain at SUSTAIN 10 | gate-off 1 kHz, before / after, FS |
|---|---|---|---|---|---|
| 0 | -0.0002 | 1.46e-05 | -83.46 | 0.0001 | 1.8e-05 / 1.8e-05 |
| 1 | 0.2746 | 0.00160 | -42.68 | 0.0073 | 1.2e-05 / 2.2e-05 |
| 2 | 0.8358 | 0.0372 | -15.35 | 0.1709 | 8.3e-06 / 2.1e-05 |
| 3 | 1.4247 | 0.0650 | -10.50 | 0.2987 | 1.9e-05 / 1.4e-05 |
| 4 | 1.9477 | 0.0882 | -7.85 | 0.4050 | 1.7e-05 / 2.2e-05 |
| 5 | 2.4377 | 0.1094 | -5.98 | 0.5023 | 1.2e-05 / 1.5e-05 |
| 6 | 2.9312 | 0.1305 | -4.45 | 0.5992 | 2.5e-05 / 2.0e-05 |
| 7 | 3.4840 | 0.1538 | -3.02 | 0.7065 | 2.1e-05 / 1.7e-05 |
| 8 | 4.0479 | 0.1775 | -1.77 | 0.8152 | 2.1e-05 / 1.7e-05 |
| 9 | 4.6882 | 0.2043 | -0.56 | 0.9380 | 1.6e-05 / 1.7e-05 |
| 10 | 5.0122 | 0.2177 | 0.00 | 1.0000 | 2.0e-05 / 2.4e-05 |

At SUSTAIN 10 the output is 0.2177 FS for 0.504 V in: −7.29 dB re 1 FS per volt, with the interface trim at +20 dB.

- **The gain is linear in EG2's volts, not exponential.** Between 1.3 and 5 V,
  gain/gain₁₀ = 0.0085 + 0.2068·V − 0.0018·V², with at most 0.07 % residual.
  - The slope eases off by 12 % from 1 V to 5 V (0.217 per volt over marks 2→3, 0.191 over 9→10).
  - Extrapolated, it reaches zero gain at −0.04 V.
  - A dB-linear (exponential) fit leaves 7.3 dB rms, and a power law 3.4 dB.
- **Below about 1 V there is a soft threshold.** The transient curve, read from the DECAY-0 falls of all 11 takes
  (`vca_law.transient_curve`), gives 0.171 at 0.84 V, 0.110 at 0.59 V and 0.056 at 0.38 V. At 0.27 V the gain is
  −42.7 dB (VCA-sus-01), 19 dB under the linear extrapolation. The gain is effectively off below about 0.25 V.
  Between the bins the transient points agree with the steady marks to better than 0.5 % of full gain. So the
  difference in latency between the analogue input and the ES-6 doesn't distort this curve.
- **Gate-off leakage is −78.8 to −88.4 dB below SUSTAIN 10** (median −81.6 dB). That is 20 dB above the floor
  measured at 1.1 kHz (−101 dB). With the gate held at SUSTAIN 0 the level is the same (−83.5 dB), so this is a
  fixed bleed at about −80 dB. It does not come from EG2's rest voltage (−0.2 mV). The takes can't tell whether
  it passes through the VCA or around it.

## 6. Repeatability

- **EG-AR-05 against EG-AR-05-end.** These were about 2 h apart, with the knobs reset by hand.
  - EG1: attack −0.84 %, release +0.70 %.
  - EG2: attack +0.10 %, release −0.79 %.
  - Held levels: +0.01 % (EG1) and +0.07 % (EG2).
  - EG2's attack end: 4.780 against 4.784 V.

  So knob resetting is good to about 1 %.
- **Mark 0 over 125–156 takes across the session.**
  - EG1: attack 10–90 % 2.654 ± 0.002 ms; held level 4.8824 ± 0.0005 V; release tail τ 7.81 ± 0.01 ms.
  - EG2: release τ 1.353 ± 0.001 ms; onset 7.386 ± 0.002 ms; held level 5.011 V (5.013 V after 2 s or more).
- **KBD-hold (EG1 and EG2 RELEASE 5).** The tapped note at 8.52 s found EG1 at 0.642 V and EG2 at 1.244 V, after
  2.00 s of release. Releasing from 4.882 and 5.010 V with EG-AR-05's fits predicts 0.639 and 1.245 V. The second
  key at 2.5 s and the legato 60→64 at 11.5 s give no new KBD TRIG edge, and neither EG moves by more than 3 mV:
  the keyboard does not retrigger on legato.
- **Against 2026-11-06 at mark 5** (ENV-attack5, ENV-decay5):
  - EG1 attack 10–90 %: 2.073 s then, 2.093 / 2.076 s now.
  - EG1 release to 63 %: 1.025–1.062 s then, 1.005 / 1.012 s now.
  - EG2 attack 10–90 %: 0.948 s then, 0.919 / 0.920 s now.
  - EG2 release to 63 %: 1.442–1.460 s then, 1.421 / 1.410 s now; τ 1.50 s then, 1.44 s now.

  All within 1–5 %, which is the size of a knob reset. EG2's decay at mark 5 took 1.155 s to 63 % at SUSTAIN 5
  then and 1.279 s at SUSTAIN 0 now. That 10 % gap is larger than the rest. The pot effect above would make
  SUSTAIN 5 slower, not faster, so it is probably the DECAY knob's setting.

## Surprises and gaps

- **Surprises:** the fixed 7.39 ms latency before EG2 starts; the SUSTAIN-dependent DECAY-0 time constant (6.6 to
  38 ms); EG2 REV referenced to the sustain level; EG1's release start depending on the gate's history; and the
  shared taper with its steep step between marks 6 and 7.
- **EG-AR-10 started with leftover from EG-AR-09** (EG2 at 34 mV, EG1 at 9 mV), whose 34 s release hadn't finished.
  The rest level is subtracted, so the times stand.
- **EG2-hold-09 and -10 outlast the 12 s take**, so only "more than 11 s" is known. The HOLD law for marks 9–10 is
  missing.
- **HOLD's origin can't be told** from one gate length (gate on or gate off).
- **EG1 OUT and the REV outputs were not checked for loading.**
- **EG2's attack end at mark 3 is unreliable** (4.894 V), as explained in section 1.

## What this means for the emulation

1. **D121's open "laws of the three EG2 controls" are settled for this clone, and EG1's law comes with them.**
   - All EG time knobs share one taper: the median row of the normalised table.
   - Each knob scales to its own mark-10 time:
     - EG1: attack τ 5.98 s, release τ 6.86 s, DELAY 6.62 s.
     - EG2: attack 63 % in 4.0 s (τ 10.2 s toward 2 × full), decay τ 9.9 s, release τ 9.6 s, HOLD more than 11 s.
   - Each knob keeps its own mark-0 floor, from the tables.

   The drawn rheostats' track fractions at mark 5 (2026-11-06: 0.155 EG1, and 0.097, 0.175, 0.215 for EG2's
   attack, decay and release) differ only because the drawn RC values differ from the clone. Here every control
   sits at 0.14–0.16 of its travel at mark 5.
2. **D91: choose (b), the attack's threshold.**
   - Unloaded, this K-2's SUSTAIN 10 is 5.05 V, while its attack ends at 4.80–4.84 V (marks 4–10) or peaks at
     4.97 V (mark 0).
   - The drawn circuit (D35, 4.3 kΩ) holds 4.93 V and, by D91's 1.10 ratio, peaks near 5.4 V.
   - So most of the mismatch is the attack threshold, about 10 % too high in the drawing. R169 needs only a 2–3 %
     change in the sustain top (5.05 against 4.93 V). R169 at 3.6 kΩ alone, option (a), would put the sustain top
     well above the reference.
3. **SUSTAIN is a pot with source resistance.** Model its output resistance (fit above) in series with the decay
   path. It sets DECAY 0's speed (6.6–38 ms) and the REV output's behaviour during the decay. An ideal voltage
   source would make every DECAY-0 fall 6.6 ms.
4. **The VCA is linear in volts with a soft threshold around 0.25–1 V**, plus an approximately −80 dB bleed. This
   bears on D96, D97 and D121. For either `circuit::Vca` (Early or Klm307), the test is its gain against EG2 volts
   on the table above. The takes can't name the topology. An exponential converter is ruled out.
5. **Timing details worth carrying:**
   - EG2's onset 7.4 ms after the gate. The VCA follows it, so note onsets on the audio lag the gate by about
     8–10 ms. Check the drawn S-trigger and pulse network for an equivalent.
   - EG1 releasing within 0.3–4.4 ms, depending on the gate's history.
   - EG2's release starting 3.8 ms after the gate.
6. **REV outputs (if exposed):**
   - EG1 REV = full − EG1.
   - EG2 REV = 1.074·V_sustain − 1.085·EG2.
