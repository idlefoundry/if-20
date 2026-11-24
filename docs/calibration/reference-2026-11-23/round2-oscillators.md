# Round 2: FM, the FM switch, VCO 2 PITCH, PWM IN, the MIDI range, HOLD and MG FREQ 0 (session of 2026-11-23)

This section reports what round 2's takes (212–294, the `r2-` blocks of `stages23.py`) say about the K-2 MK II's
frequency modulation, the FM switch, VCO 2's PITCH dial, PWM IN, the keyboard's MIDI range, EG2 HOLD and the MG's
slowest mark. Every number comes from `results.json` beside this file. That file is written by `run_all.py`, which
runs `fm.py`, `pitch2.py`, `pwm.py` and `misc.py` on the WAVs in `takes/`. Where round 1's values are combined with
round 2's, they are read from `analysis/osc/results.json` and `analysis/eg/results.json`, and each is labelled. The
machine-readable per-mark values for the calibration fit are in `results.json` under `laws`. The filters' round-2
takes are reported in `analysis/r2-filter`.

**Conventions** (round 1's, with these additions):
- **Volts** on the ES-6 come through `es6-cal.json` and are *loaded* readings. EG2 OUT reads 0.7 % low, so multiply by
  1.0074 for the unloaded output. The other outputs weren't loading-checked.
- **PWM IN volts** come from ES-3 out 2's metered law (`es3-meter.json`: gain 1.004375, +5 mV, open circuit)
  applied to the nominal `pwmramp2` program. The timing comes from each take's own B2 copy, fitted to the same
  program. B2 isn't used for the level, but it serves as a check (see "PWM IN").
- **Cents for VCO 1** are relative to VCO 1 at 8' and MIDI 60 in round 1 (VCO1-saw-8, 259.844 Hz), unless stated.
- **Pitch under modulation** is read period by period from the saw's reset edges, so a 1 kHz vibrato or a
  6-octave sweep is followed without smearing. Static notes use round 1's comb fit. VCO 2's frequency under
  audio-rate FM is read from the slope of its saw ramp (see "The FM switch").
- **Timing between the main audio and the ES-6:** the main audio lags the ES-6 by 0.69–0.80 samples (15–17 µs),
  measured from the ES-3 sweep in SW-LP10-pk0 and R2-SW-HP00-pk0. It is corrected for in the FM lag fits and
  ignored elsewhere.
- **Which take is used:** round 1's rule. RANGE-hi-r2 is the take of record; the superseded RANGE-hi is used as a
  repeat.

## FM EG1 depth law

FM-EG1-mm sets FM EG1 at 1, 2, 4, 6, 8 and 10, with EG1 ATTACK 5 and a MIDI 60 note held for 8 s. Each table row
fits VCO 1's pitch in every period against EG1 OUT (A1) over the whole attack. Periods below 12 Hz are left out:
the main audio's high-pass blurs their resets. That costs only mark 10's first 0.25 s (EG1 under 1.08 V).

| mark | cents per volt | zero-shift EG1 (V) | rms resid (cents) | max resid | quadratic (c/V²) | EG1 range used (V) | VCO 1 range (Hz) | c/V against EG1 REV |
|---|---|---|---|---|---|---|---|---|
| 1 | 18.17 | 4.877 | 0.80 | 1.98 | -0.001 | 0.06–4.88 | 247.0–260.1 | -18.20 |
| 2 | 59.01 | 4.877 | 0.76 | 1.86 | -0.001 | 0.07–4.88 | 220.6–260.1 | -59.10 |
| 4 | 132.24 | 4.879 | 0.75 | 1.88 | -0.004 | 0.08–4.88 | 180.1–260.0 | -132.44 |
| 6 | 194.69 | 4.880 | 0.74 | 1.91 | -0.006 | 0.08–4.88 | 151.5–260.0 | -194.98 |
| 8 | 659.37 | 4.880 | 0.76 | 2.01 | -0.044 | 0.16–4.88 | 43.1–259.5 | -660.30 |
| 10 | 1310.0 | 4.881 | 0.80 | 1.97 | -0.091 | 1.08–4.88 | 14.6–259.2 | -1311.9 |

**Findings:**
- **The law is exactly exponential (linear in cents).** A straight line in volts leaves 0.74–0.80 cents rms at every
  mark, over pitch swings of up to 6.4 octaves. The quadratic terms are at most 0.09 c/V², which is under 2 cents
  across the whole swing.
- **FM EG1 lowers the pitch, and the shift is zero when EG1 is at its full level.** The zero-shift point is
  4.877–4.881 V at every mark, which is EG1's held level (4.875–4.876 V in the same takes). So the note sits at the
  keyboard pitch once the attack is complete, and it rises into that pitch from below as EG1 attacks. At mark 10
  and EG1 = 0 V, the line puts VCO 1 6394 cents under the note.
- **The source is EG1 REV with a negative depth.** In these takes EG1 REV (A3) is 4.8775 V − 0.9985 × EG1. Against
  EG1 REV, the pitch fits with the same slope, negated, and an intercept within 0.1 to 4.6 cents of the round-1
  pitch. Read as offsets in the source, those intercepts are 3.5–8 mV, which is within the ES-6's zero accuracy
  (about 5 mV). The data can't tell an inverted EG1 REV from EG1 minus a reference equal to its full level; the two
  are the same signal to within 0.15 %.
- At the gate's end, EG1 REV is still 8–9 mV above 0, so the pitch is 0.3 cents (mark 1) to 5.6 cents (mark 10)
  under the round-1 pitch.

## FM MG depth law

FM-MG-mm sets FM MG at 1, 2, 4, 6, 8 and 10, with MG FREQ 1 (0.962 Hz), MG WAVE 5, the FM switch OFF and MIDI 60
held for 5 s (4.8 MG cycles). Each row fits the pitch in every period against the MG triangle (A6), with the
triangle shifted by a lag that is searched for. The "vibrato p-p" column is the slope × 5.215 V, the triangle's
peak-to-peak level in round 1 and in MG-freq-00-L.

| mark | cents per volt | vibrato p-p (cents) | best lag (ms) | lag band (ms) | rms resid (cents) | max resid | quadratic (c/V²) | c/V rising / falling | at 0 V (cents) |
|---|---|---|---|---|---|---|---|---|---|
| 1 | 16.45 | 85.8 | +0.06 | -0.64 to +0.76 | 0.84 | 1.98 | -0.003 | 16.450 / 16.455 | +0.09 |
| 2 | 57.94 | 302.2 | +0.02 | -0.18 to +0.12 | 0.83 | 1.94 | +0.001 | 57.94 / 57.95 | +0.22 |
| 4 | 133.08 | 694.0 | 0.00 | 0.00 to +0.10 | 0.88 | 2.25 | -0.001 | 133.08 / 133.07 | +0.36 |
| 6 | 197.34 | 1029.1 | +0.02 | ±0.05 | 0.89 | 2.29 | -0.010 | 197.34 / 197.33 | +0.49 |
| 8 | 678.25 | 3537.1 | +0.02 | ±0.05 | 1.60 | 13.9 | -0.044 | 678.31 / 678.18 | +1.55 |
| 10 | 1322.5 | 6897.0 | +0.02 | ±0.05 | 3.61 | 13.0 | -0.43 | 1322.7 / 1322.4 | +2.47 |

The lag band is the range of lags over which the rms residual stays within 1 % of its minimum.

**Findings:**
- **Exponential and in phase.** The pitch rises with the triangle's volts, with no measurable lag: under 0.1 ms
  from mark 2 up, and within ±0.7 ms at mark 1. The rising and falling halves of the triangle give the same slope
  to 0.02 %, so there's no hysteresis. At marks 1–6 the residual is the tracker's noise (0.83–0.89 cents rms).
- **At marks 8 and 10 the residual grows** to 1.6 and 3.6 cents rms, with peaks of 13–14 cents. A quadratic term
  of −0.43 c/V² at mark 10 accounts for about 3 cents of that across the swing. So the law stays exponential to
  within 0.2 % of a 6900-cent swing.
- **The intercept grows with depth** (+0.09 to +2.47 cents at 0 V). As an offset that is 1.9–5 mV on A6, which is
  again within the ES-6's zero accuracy. VCO 1 itself sits within 0.1 cents of round 1.
- **VCO 2 gets the same MG FM.** FMSW-v2-off (VCO 2 alone, FM MG 6, FM OFF) gives 197.09 c/V, 0.9987 times VCO 1's
  197.34, with no lag.

**The taper** (depth relative to mark 10), compared with round 1's LEVEL amplitude law:

| mark | 1 | 2 | 4 | 6 | 8 | 10 |
|---|---|---|---|---|---|---|
| FM EG1 | 0.0139 | 0.0450 | 0.1009 | 0.1486 | 0.5033 | 1 |
| FM MG | 0.0124 | 0.0438 | 0.1006 | 0.1492 | 0.5128 | 1 |
| LEVEL (round 1) | 0.019 | 0.062 | 0.150 | 0.222 | 0.682 | 1 |
| FM / LEVEL | 0.65–0.73 | 0.71–0.73 | 0.67 | 0.67 | 0.74–0.75 | 1 |

- **FM EG1 and FM MG share one taper**, to 0.002 of full scale at marks 1–6 and 0.01 at mark 8.
- **Per volt the two depths are equal**, to within 1–3 % at marks 2–10. FM EG1's c/V divided by FM MG's is 1.018,
  0.994, 0.987, 0.972 and 0.991. At mark 1 it is 1.105, where the pots' first few degrees decide.
- **It is the same two-slope shape as the LEVEL pots**, with the knee between 6 and 8, but scaled: FM is 0.67–0.75
  of LEVEL's fraction at marks 1–8. Read as a law in mark 10's units, the step 6→8 is ×3.4 for FM and ×3.1 for
  LEVEL. My reading (judgement) is that the pots are the same A-taper part and that LEVEL's mark 10 is compressed by
  the mixer (round 1 found a 0.76 dB harmonic compression at LEVEL 10). Marks 3, 5, 7 and 9 weren't recorded for
  either FM knob.

## The FM switch

**What the switch routes** (FMSW-v1-on, FMSW-v2-on and FMSW-v2-off, all at FM MG 6 and MG FREQ 1; FM-MG-06 has the
same panel with the switch OFF):
- **VCO 1 loses the MG.** With FM ON, VCO 1's pitch against the triangle is 0.0023 c/V, 1.2 × 10⁻⁵ of FM-MG-06's
  197.34 c/V. Its remaining wobble is 3.3 cents p-p (1.07 cents rms). The same tracker on the steady FM-off saw of
  CHK-open-end reads 2.9 cents p-p (0.88 rms), so the wobble is the tracker's floor plus at most a few tenths of a
  cent.
- VCO 1's waveform matches round 1's FM-off saw (CHK-open-r2) within 0.02–0.28 dB at h2–h10, relative to 1/n. So
  VCO 1 isn't frequency-modulated by its own output.
- VCO 1 sits 3.0 cents above its FM-off pitch (FM-MG-06 at 0 V): 260.367 Hz against 259.92 Hz.
- **VCO 2 loses the MG too.** Its mean frequency in 0.1 s blocks follows the triangle by only 0.20 c/V (FM OFF: 197.09
  c/V).
- **VCO 2 is frequency-modulated at audio rate by VCO 1's saw.**
  - The spectrum has lines at h·f2 + k·f1, with f1 = 260.37 Hz (VCO 1) and a mean f2 of 284.40 Hz. These are the
    clusters every 24.03 Hz (f2 − f1) that the first look saw.
  - The modulator's frequency, read from VCO 2's ramp, is VCO 1's own to 0.03 cents.
- My reading: the FM switch takes the FM MG knob off the MG and puts VCO 1's saw on it, and the result reaches VCO
  2 only. The ±9.6 Hz "sidebands" beside VCO 1 in a 0.25 s spectrum of FMSW-v1-on are the Hann window's first
  sidelobes (−31 dB), not modulation.

**How the FM was measured.** A saw core's ramp rate is proportional to its frequency. On FMSW-v2-off, under slow MG
vibrato from 193 to 341 Hz, the ramp slope in 40 ms blocks tracks the period-by-period frequency with r = 0.9999,
and their ratio is constant to 0.28 %. In FMSW-v2-on, the slope between resets was regressed on a 40-harmonic
Fourier series in VCO 1's phase, in nine 0.5 s blocks (R² 0.48, the rest being the saw's own detail). That gives
VCO 2's instantaneous frequency through one VCO 1 cycle (`fm_switch.png`).

| quantity (FMSW-v2-on, FM MG 6) | value |
|---|---|
| modulator (VCO 1) | 260.37 Hz (block spread 0.02 Hz) |
| VCO 2 mean frequency | 284.40 Hz |
| VCO 2 log-mean frequency (time domain) | 257.1 Hz |
| VCO 2 FM-off centre (FMSW-v2-off, at 0 V) | 258.45 Hz |
| waveform | a jump up, then an exponential fall through the VCO 1 cycle |
| exponential ramp (time domain, 10–90 % of the cycle) | 563.5 → 117.3 Hz, **2717 cents p-p**, 3.9 Hz rms residual |
| straight ramp (time domain) | 484 → 65 Hz, 16.3 Hz rms residual |
| log2 f harmonics × h re h1 (h = 2…10) | 1.02, 1.03, 1.05, 1.05, 1.09, 1.10, 1.09, 1.13, 1.19 |
| spectral fit, ideal-saw exponential FM (11 lines over 100 Hz) | **2933 cents p-p**, 0.17 dB rms (rising ramp: 2998, 0.08 dB) |
| equivalent MG triangle volts p-p (cents p-p ÷ VCO 2's 197.09 c/V) | 13.8 V (time domain), 14.9 V (spectral) |

**Findings:**
- **The FM is exponential.** An exponential ramp fits the instantaneous frequency four times better than a straight
  one (3.9 against 16.3 Hz rms). The mean frequency rises by 166 cents over the FM-off centre while the log-mean
  stays close to it, which is what exponential FM does and linear FM doesn't.
- **The modulator is a saw.** log2 f has harmonics close to 1/h (h × amplitude 1.02–1.19 of h1 up to h10).
- **The depth at FM MG 6 is 2720–2930 cents p-p.** The time-domain fit is the lower bound: the regression and the
  block averaging smooth the jump. A saw FM'd by the regressed waveform puts most sidebands 1–3 dB under the
  measured ones (24 Hz excepted, which the high-pass cuts). The ideal-saw spectral fit matches 11 lines to 0.17 dB
  rms at 2933 cents.
  - The spectral magnitudes can't tell the ramp's direction: rising fits slightly better, 0.08 against 0.17 dB.
  - The time domain shows an unambiguous jump up, then a fall.
- **In MG volts**, VCO 1's saw acts like a 13.8–14.9 V p-p triangle on the same knob. Whether that is a ±7 V saw at
  unity, or a smaller saw with gain, can't be told without probing VCO 1's saw inside the unit (judgement).
- **Only one FM MG mark (6) was recorded with the switch ON.** If the switch only swaps the knob's input (my
  reading), the law at other marks is this depth × the FM MG taper above. That is unverified.
- **A static shift from the switch** is small and not resolved.
  - VCO 2's log-mean under FM is −9 cents (time domain) or −37 cents (spectral fit) from its FM-off centre, at the
    same untouched PITCH setting. That brackets the shift at about −40 to 0 cents.
  - FMSW-p3 (round 1, FM ON, depths 0, PITCH +3) is 20.6 cents above VCO2-pitch-08 (round 2, FM OFF, PITCH +3) at
    MIDI 60: 749.12 against 740.26 Hz. But PITCH was set by hand in each round, and near +3 a re-set error of 0.03
    mark is 20 cents. PITCH centre itself differs by 27.5 cents between the rounds (see the next section), so this
    comparison can't isolate a switch effect.
  - Round 1's SCALE stretch for FMSW-p3 (×2.948 at MIDI 24 down to ×2.938 at 88) stands. VCO2-pitch-08 has only
    MIDI 60.

## VCO 2 PITCH law

VCO2-pitch-mm (round 2) plays VCO 2's saw alone at MIDI 60, with marks 0–4, 6, 8 and 9. Round 1 supplies the
centre (VCO2-saw-8), +2 (RING-p2), +3 (FMSW-p3) and +5 (RING-p5). Each mark was set by hand. Round 2's marks are
given relative to round 2's centre, 258.45 Hz: the FM-off vibrato centre of FMSW-v2-off, three takes before
VCO2-pitch-09, with PITCH at 5 untouched in between. That centre is 27.5 cents above round 1's centre
(254.39 Hz). Round 1's marks are relative to round 1's centre.

| mark | dial | source | Hz | cents re its round's centre | cents re round 1's centre | step from the mark before (cents) | residual from the 1–9 line |
|---|---|---|---|---|---|---|---|
| 0 | −5 | VCO2-pitch-00 | 56.45 | −2633.7 | −2606.3 | | +423 (end) |
| 1 | −4 | VCO2-pitch-01 | 62.68 | −2452.5 | −2425.0 | 181 | −10 |
| 2 | −3 | VCO2-pitch-02 | 92.63 | −1776.5 | −1749.0 | 676 | +53 |
| 3 | −2 | VCO2-pitch-03 | 128.43 | −1210.8 | −1183.3 | 566 | +5 |
| 4 | −1 | VCO2-pitch-04 | 183.70 | −591.1 | −563.6 | 620 | +10 |
| 5 | 0 | VCO2-saw-8 (round 1) / FMSW-v2-off centre (round 2) | 254.39 / 258.45 | 0 | 0 / +27.5 | 591 | −12 |
| 6 | +1 | VCO2-pitch-06 | 356.56 | +557.1 | +584.6 | 557 | −69 |
| 7 | +2 | RING-p2 (round 1) | 508.07 | +1197.6 | +1197.6 | 640 | −42 |
| 8 | +3 | VCO2-pitch-08 (FMSW-p3, round 1: 749.12 Hz, +1869.8) | 740.26 | +1821.8 | +1849.2 | 624 | −32 |
| 9 | +4 | VCO2-pitch-09 | 1136.85 | +2564.5 | +2591.9 | 743 | +97 |
| 10 | +5 | RING-p5 (round 1) | 1259.38 | +2769.1 | +2769.1 | 205 | −312 (end) |

**Findings:**

- **The dial is linear in cents, at about 614 cents (half an octave) a mark, from mark 1 to 9.** A straight line
  through those nine marks leaves 47 cents rms (97 at most, at mark 9). VCO 2 spans −26.3 to +27.7 semitones at
  MIDI 60, so PITCH sums into the exponential converter, as round 1's constant ratios across notes showed.
- **The end marks flatten:** 0→1 is 181 cents and 9→10 is 205 cents, against 557–743 for every step between.
  Mark 0 sits 423 cents above the line and mark 10 sits 312 cents below it. The dial saturates in its last tenth
  each way, much as the MG FREQ law flattens from mark 9 to 10.
- **The two halves are nearly symmetric.** cents(+n) + cents(−n) is −34, −13, +45, +112 and +135 cents for n = 1 to
  5, so the upper half is up to 2.5 % wider.
- **Each mark carries a hand-setting uncertainty of tens of cents**, which is most of the line's residual.
  - At 614 cents a mark, 0.05 of a mark is 31 cents.
  - PITCH centre differs by 27.5 cents between the rounds.
  - PITCH +3 reads +1869.8 cents against round 1's centre in round 1 (FMSW-p3) and +1821.8 against round 2's
    centre in round 2 (VCO2-pitch-08). Those differ by 48 cents, about 0.08 of a mark. That difference also
    includes any static shift from the FM switch (see above).
- The saw's harmonics barely change with PITCH: h2 −5.1 dB at 56 Hz and −6.6 dB at 1137 Hz. So the reading is VCO
  2's fundamental at every mark, not an octave error.
- A cubic in the mark leaves 86 cents rms and a single straight line 125 cents. The law to give the calibration is
  the table, or the 1–9 line plus the two flattened ends.

## PWM IN law

PWM-ramp-PWnn plays VCO 1's PULSE at MIDI 48 with PW at 2, 4, 6, 8 and 10. PWM IN gets 0 V, then a ramp from 0 to
+5 V, +5 to −5 V and −5 to 0 V (out 2 metered: +5.027 / −5.017 V). Duty is fitted in 0.1 s frames. "High share" is
the share of the period the recorded pulse is high, the quantity round 1's static PW table lists (77 % at PW 5).
Round 1's PWM-ramp (PW 0, 0 to +5.03 V) is the mark-0 row.

| PW | slope (points per V) | positive V / negative V | high share at 0 V | linear fit range (V) | fit rms (points) | hysteresis (points) | silent above / below (V) | high share at the last sounding frame |
|---|---|---|---|---|---|---|---|---|
| 0 (round 1) | -0.0002 | (0 to +5 V only) | 50.2 % (narrow 49.79 %) | 0–5.03 | | | never | |
| 2 | 3.19 | 3.17 / 3.21 | 50.4 % | -5.0 to +5.0 | 0.04 | 0.06–0.07 | never (66.2 % / 34.4 % at ±5 V) | |
| 4 | 7.79 | 7.70 / 7.91 | 50.5 % | -3.8 to +3.8 | 0.13 | 0.08–0.15 | never (88.8 % / 11.0 % at ±5 V) | |
| 6 | 11.88 | 11.75 / 12.08 | 50.6 % | -2.5 to +2.5 | 0.15 | 0.15–0.24 | +4.16 / -4.15 | 98.4 % at +4.14 V, 1.9 % at -4.02 V |
| 8 | 16.31 | 16.16 / 16.60 | 50.5 % | -1.8 to +1.8 | 0.16 | 0.15–0.24 | +3.14 / -3.01 | 98.3 % at +3.02 V, 2.5 % at -2.88 V |
| 10 | 19.87 | 19.70 / 20.13 | 50.4 % | -1.5 to +1.5 | 0.15 | 0.18–0.22 | +2.53 / -2.48 | 98.4 % at +2.50 V, 2.0 % at -2.39 V |

"Silent" means VCO 1's fundamental has fallen more than 30 dB under its level at 0 V. The main audio then falls to
−63 to −64 dBFS, the open voice's floor. Hysteresis is the largest difference, up leg against down leg at the same
volts. Below a 10 % narrow part, the frame's side (high or low) is taken from its sounding neighbours, because the
time-domain test fails there.

**The PW knob as PWM IN's depth**, compared with round 1's static PW law (no jack in PWM IN):

| PW | 2 | 4 | 6 | 8 | 10 |
|---|---|---|---|---|---|
| slope (points per V) | 3.19 | 7.79 | 11.88 | 16.31 | 19.87 |
| slope ÷ PW 10 | 0.160 | 0.392 | 0.598 | 0.821 | 1 |
| slope per mark (points per V) | 1.59 | 1.95 | 1.98 | 2.04 | 1.99 |
| static high share, no jack (round 1) | 59.4 % | 71.5 % | 82.8 % | 94.5 % | (silent) |
| static (high − 50) ÷ slope = equivalent volts | 2.94 | 2.76 | 2.76 | 2.73 | |

**Findings:**
- **With a jack in PWM IN, the PW knob is the depth of PWM IN, and 0 V gives a square** (50.4–50.6 % high) at every
  mark. The duty swings both ways around the square: positive volts widen the high part, negative volts narrow it.
  At PW 0 nothing moves, which is why round 1's PWM-ramp measured nothing.
- **The duty is linear in volts until the pulse closes.**
  - The fits leave 0.04–0.16 points rms.
  - The slope's straight line reaches 0 % or 100 % at 49.3–50 points from the square, exactly where the output
    goes silent (PW 6: 4.15 V × 11.88 = 49.3 points; PW 8: 3.07 V × 16.31 = 50.1; PW 10: 2.50 V × 19.87 = 49.7).
    So there is no soft saturation. The last sounding frames are 98.3–98.4 % high on the positive side and
    1.9–2.5 % on the negative side.
  - Negative volts are 1.4–2.7 % steeper than positive.
  - Hysteresis is under 0.25 points.
- **The depth taper is linear in the mark:** about 2.0 points per volt per mark from PW 4 to 10, and 1.6 at PW 2.
  It is not the A-taper of the FM and LEVEL pots.
- **The static PW law is this same path with PWM IN normalled to about +2.75 V.** Static (high − 50 %) ÷ slope is
  2.73–2.76 V at PW 4–8. PW 2 gives 2.94 V, where the static law's own offset shows (round 1: narrow duty
  52.2 − 5.85 × mark, held at a square below mark 1). That is a K-2 departure from the drawing, which has no PWM
  jack. The 2.75 V reference is inferred, not probed (judgement).
- The static PW law goes silent between marks 8 and 9 (round 1: at mark 8.93). On this path that is 2.75 V ×
  slope reaching 50 points, which happens at about 18.2 points per volt, PW 9.0–9.1. That agrees.
- **The volts check:**
  - B2's fit to the nominal program gives ×1.01447–1.01450 and +2.7 mV in all five takes (0.18–0.19 mV rms
    residual). ES-3 out 3's meter gain is 1.014375 (+5 mV), so on these DC ramps B2 agrees with the meter to
    0.01 %.
  - The 0.86 % shortfall noted in round 1 doesn't appear here. It may belong to the audio-frequency sweeps
    (judgement).
  - The B2 lag is 12396–12399 samples, the calibrated latency.

## MIDI range

RANGE-hi-r2 plays VCO 1's saw at 8' on MIDI 21, 23, 84, 88, 90, 91, 92, 93, 94 and 95, 1.2 s each. RANGE-hi (the
superseded first copy, same panel and program) is a repeat. "re law" compares each note with round 1's laws
extrapolated: KBD CV = 1.00024 × 2^((n−48)/12) V − 2.3 mV, and VCO 1 = 130.05 Hz/V × CV + c (VCO1-saw-8).

| MIDI | gate | Hz | re A440 | re law (cents) | re law (%) | KBD CV (V) | law's CV (V) | first copy, re law (cents) | repeat difference (cents) |
|---|---|---|---|---|---|---|---|---|---|
| 21 | yes | 27.10 | -25.3 | +3.87 | +0.22 | 0.2085 | 0.2080 | +2.09 | +1.77 |
| 23 | yes | 30.44 | -24.3 | +2.73 | +0.16 | 0.2342 | 0.2337 | +1.98 | +0.74 |
| 84 | yes | 1040.7 | -9.6 | +0.61 | +0.036 | 8.000 | 8.000 | +0.20 | +0.41 |
| 88 | yes | 1311.4 | -9.4 | +0.69 | +0.040 | 10.08 | 10.08 | +0.23 | +0.46 |
| 90 | yes | 1472.0 | -9.4 | +0.68 | +0.039 | (clipped) | 11.31 | +0.22 | +0.46 |
| 91 | yes | 1559.5 | -9.4 | +0.65 | +0.037 | (clipped) | 11.99 | +0.23 | +0.41 |
| 92–95 | no | | | | | (holds 91's) | 12.7–15.1 | | |

**Findings:**
- **The K-2 answers MIDI 21 to 91 and ignores 92 to 95.** Notes 92–95 give no KBD TRIG gate and no sound: the main
  audio stays at −70 to −72 dBFS. Notes below 21 weren't sent.
- **Pitch follows round 1's laws to within 0.7 cents (0.04 %) at 84–91** and 3.9 cents (0.22 %) at 21. So the
  Hz/V CV law and VCO 1's own law both hold, extrapolated, above MIDI 88, where the ES-6 can't read the CV. The
  first look's "within 0.15 %" for 84–91 is conservative; the deviation is 0.04 %.
- At MIDI 21 and 23 the CV is 0.5 mV above the law. Round 1 found a −2.3 mV CV offset fitted over 24–88, so the
  lowest notes are where an ES-6 zero error of a few mV matters most.
- The two copies, 51 s apart, agree within 0.4–0.5 cents at the top and 0.7–1.8 cents at the bottom.

## EG2 HOLD

**Origin** (EG2-hold-05-g1, HOLD 5 under a 1.0 s note, against round 1's EG2-hold-05 under a 0.1 s note; both
measured here with round 1's EG code and its 50 % rule):

| take | gate (s) | EG2 falls 50 % after gate on (s) | after gate off (s) | plateau (V) | EG2 start after gate on | EG2 fall 90–10 | EG1 falls 50 % after gate off |
|---|---|---|---|---|---|---|---|
| EG2-hold-05 (round 1, 15:51) | 0.1013 | 2.2126 | 2.1114 | 5.010 | 7.396 ms | 3.1 ms | 7.48 ms |
| EG2-hold-05-g1 (round 2, 20:36) | 0.9992 | 3.2077 | 2.2085 | 5.012 | 7.396 ms | 3.1 ms | 9.42 ms |

**Findings:**
- **HOLD counts from gate off.** The fall moved 0.995 s later for a gate 0.898 s longer. Counted from gate on, the
  fall wouldn't have moved at all, since HOLD 5 outlasts both gates.
- **The extra is 97.6 ms**, 4.6 % of the hold measured from gate off. What can be established:
  - **Panel and timing chain:** the two takes have the same EG2 start latency (7.396 ms), plateau level, and fall
    shape (90–10 % in 3.1 ms, the RELEASE-0 fall). So the extra is in the hold time itself, not in EG2's attack
    or release.
  - **A re-set knob:** HOLD 5 had to be set again by hand for round 2. At HOLD's local slope (0.384 s per mark
    between marks 4 and 6), 97.6 ms is 0.25 of a mark. In round 1, four time knobs re-set by hand for EG-AR-05-end
    reproduced their times to 0.09–0.84 %, so a 4.6 % re-set error on HOLD would be five times the worst seen.
  - **A gate-length dependence:** taken at face value, the two gates fit hold-after-gate-off = 2.100 s + 0.109 ×
    gate. A timing capacitor that charges during the gate and isn't full after 0.1 s would behave like this.
  - **A second gate-length effect in the same pair:** EG1 falls 9.42 ms after gate off under the 1.0 s note,
    against 7.48 ms under the 0.1 s note. Round 1 had 7.49 ms in every 0.1 s hold take. So something in the gate-off
    path also depends on how long the gate was held.
- **My reading (judgement):** the extra is more likely a real gate-length dependence than a knob re-set, but two
  gates at one mark can't separate the two or give the law. The take that settles it is HOLD 5 under gates of 0.1,
  0.3, 1.0 and 3.0 s, recorded together without touching the knob.

**HOLD law, completed** (0.1 s gate; marks 0–8 from round 1's 12 s takes, 9 and 10 from round 2's 30 s takes):

| mark | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| fall after gate on (s) | 0.103 | 0.344 | 0.853 | 1.406 | 1.852 | 2.213 | 2.621 | 6.096 | 10.337 | **14.27** | **15.42** |
| fall after gate off (s) | 0.005 | 0.243 | 0.753 | 1.306 | 1.751 | 2.111 | 2.521 | 5.997 | 10.236 | **14.17** | **15.32** |
| normalised (from gate off) | 0 | 0.016 | 0.049 | 0.085 | 0.114 | 0.138 | 0.164 | 0.391 | 0.668 | 0.925 | 1 |
| round 1's median time-knob law | 0 | 0.017 | 0.055 | 0.092 | 0.126 | 0.148 | 0.175 | 0.354 | 0.646 | 0.912 | 1 |
| HOLD ÷ EG1 DELAY | | 3.03 | 2.32 | 2.35 | 2.25 | 2.32 | 2.31 | 2.49 | 2.34 | 2.34 | 2.33 |

- **Marks 9 and 10** fall 14.27 s and 15.42 s after gate on. The ratios 8→9 (1.385) and 9→10 (1.081) sit inside
  round 1's spread for every other time knob (1.38–1.44 and 1.06–1.14).
- HOLD stays at about 2.33 × EG1 DELAY at the same mark (2.25–2.49 from mark 2 to 10).
- Its normalised curve follows the other time knobs' within 0.01 at marks 1–6, 8 and 9 (0.925 at mark 9
  against their 0.878–0.943). At marks 2, 4 and 5 it sits 0.001–0.003 under their lowest, and at mark 7 it is
  0.391 against their 0.335–0.370. So HOLD has the same dial law, with mark 7 set or built slightly long.

## MG FREQ mark 0

MG-freq-00-L: MG FREQ 0, MG WAVE 5, 50 s, of which 43 s are four whole cycles. Frequency is measured from the
square's rising edges. Levels come from A6 (triangle) and B5 (square).

| quantity | round 2 (4 cycles) | each cycle | round 1 (EG-AR-00, 2 cycles) |
|---|---|---|---|
| frequency | 0.09291 Hz (10.763 s) | 0.09291 Hz in all four | 0.09296 Hz |
| triangle rise share | 0.6155 | 0.6155 in all four | 0.615 |
| rise share from the slopes | 0.6154 (rise 0.787 V/s, fall 1.259 V/s) | | |
| square high share | 0.3845 | 0.3845 in all four | 0.385 |
| triangle | −2.670 to +2.545 V (5.215 V p-p, −0.061 V mean) | ±1 mV cycle to cycle | −2.672 to +2.544 V |
| square | 0.004 V / 4.938 V | | 0.005 / 4.941 V |
| triangle h2…h5 (dB re h1) | −15.0, −25.1, −23.6, −39.8 | | −15.1, −25.1, −23.6, −40.1 |

**Findings:**
- **Mark 0 is 0.0929 Hz, now on four cycles that agree to five figures.** That is 0.05 % under round 1, and 3.38
  octaves under mark 1 (0.9694 Hz).
- **The asymmetry is real.** The triangle rises 1.60 times more slowly than it falls, so the rise takes 61.5 % of
  the cycle. Marks 1–10 take 51–52 % (round 1).
- **The square is high while the triangle falls** (its rising edge is at the triangle's peak), for 38.45 % of the
  cycle, which is one minus the rise share. The first look's 36.1 % doesn't reproduce; round 1's 38.5 % does.
- My reading (judgement): an offset current that is negligible at the faster marks shows at mark 0, where the
  charging current is smallest. If it were a constant current, it would predict a rise share of about 0.511 at
  mark 1 against the measured 0.524, so a fixed asymmetry of about 1–2 % is also present at every mark.

## Surprises and possible data problems

1. **FM EG1 bends the pitch down, not up.** Its zero is EG1's full level (EG1 REV = 0), so the note starts low and
   rises to the keyboard pitch as EG1 attacks. A model that adds k × EG1 to the pitch will be wrong by k × 4.88 V
   whenever EG1 is at full.
2. **The FM switch is audio-rate FM of VCO 2 by VCO 1's saw, on the FM MG knob.** It removes the MG from both VCOs.
   The FM is exponential and deep: 2720–2930 cents p-p at FM MG 6.
3. **PWM IN on the K-2 is bipolar about a square, and the PW knob is its linear depth.** The static PW law is the
   same path normalled to about +2.75 V.
4. **Several first-look numbers don't reproduce:**
   - FM MG vibrato is 86/302/694/1029 cents p-p at marks 1/2/4/6 (slope × 5.215 V), against 97/273/621/922.
   - VCO 1's residual wobble with FM ON is 3.3 cents p-p, at the tracker's floor, not 36 cents.
   - MG mark 0's square is high 38.45 % of the time, not 36.1 %.
   - The MIDI-range accuracy at 84–91 is 0.04 %, not 0.15 %.
5. **B2 matches ES-3 out 3's meter gain on DC ramps (×1.0145 against 1.0144, 0.01 %).** The 0.86 % shortfall seen with the
   sweeps doesn't appear at DC.
6. **VCO 2's PITCH centre moved 27.5 cents between rounds** (re-set by hand), so cross-round VCO 2 comparisons carry
   that uncertainty.
7. **Gate length moves the gate-off timing:** EG1's fall after gate off is 1.9 ms later under a 1.0 s note, and
   HOLD is 98 ms longer.

## Gaps

- **FM depth laws:** marks 3, 5, 7 and 9 of FM EG1 and FM MG weren't recorded, and the taper between 6 and 8 rests
  on its two ends. FM EG1 was measured on one attack (EG1 ATTACK 5) only.
- **The FM switch at other FM MG marks** and with FM EG1 up isn't in the takes, and the switch's static pitch shift
  is unresolved within about 40 cents. VCO 1's saw level, which sets the 13.8–14.9 V equivalent, wasn't probed.
- **HOLD's gate dependence** rests on two gates, 4.8 hours apart, with the knob re-set between them.
- **The PWM IN reference of about 2.75 V** is inferred from the duties, not measured. PWM IN's input impedance (the
  ES-3 meter readings are open circuit) is unknown.
- **The PITCH dial** at marks 5, 7 and 10 rests on round 1's hand settings, and every mark carries a hand-setting
  uncertainty of a few hundredths of a mark (tens of cents).
- **MIDI below 21** wasn't sent.

## How to reproduce

```
cd "session-2026-11-23/analysis/r2-osc"
nice -n 10 /tmp/ms20ui/venv/bin/python run_all.py          # all modules, about 7 minutes; writes results.json
nice -n 10 /tmp/ms20ui/venv/bin/python run_all.py fm misc  # selected modules; the others are kept
nice -n 10 /usr/bin/python3 plots.py                       # fm_laws.png, fm_switch.png, pitch_pwm.png, hold_law.png
```

The scripts read `takes/`, `manifest.jsonl`, `es6-cal.json`, `es3-meter.json` and `stages23.py`, plus round 1's
`analysis/osc/results.json` and `analysis/eg/results.json`. They import round 1's `analysis/osc/common.py`,
`analysis/osc/mg_noise.py` and `analysis/eg/egio.py` read-only, with bytecode writing off. `plots.py` needs
matplotlib, which the session venv lacks, so it runs under the system Python, as `analysis/filter/plots.py` does.
Nothing opens the audio device or sends MIDI.
