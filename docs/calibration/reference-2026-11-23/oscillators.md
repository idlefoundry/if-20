# Oscillators, keyboard, mixer, MG, noise and the voices (session of 2026-11-23)

What the takes of 2026-11-23 say about the K-2 MK II's two VCOs, its keyboard CV and portamento, the mixer's
LEVEL pots, the MG, the two noise outputs and the six voice patches. Every number comes from `results.json` beside
this file. The JSON is written by `run_all.py`, which runs `vco.py`, `pw.py`, `porta.py`, `mix.py`, `mg_noise.py`
and `voices.py` on the WAVs in `takes/`. `tables.py` prints the tables below from that JSON. Envelopes, the VCA and
the filters are covered in other sections.

**Conventions** (the same as the 2026-11-06 report, with a few additions):
- **Cents "re A440"** are cents from 12-TET with A4 = 440 Hz. This is the first report's "cents from equal
  temperament". **Cents "@60"** are anchored at the same take's MIDI 60.
- **Harmonics** are least-squares amplitudes at exact multiples of a comb-fitted f0, in dB relative to the
  fundamental. They are read from the main audio (828ES Analog 1 at +20 dB, not voltage-calibrated), with both
  filters open (HP 0, LP 10, PEAK 0) and VOLUME 10. Above about 8 kHz they include the open path's own roll-off.
  Below about 60 Hz they include the high-pass of the interface and of HP 0, so harmonic levels and waveshapes are
  only quoted where the fundamental is at least about 60 Hz.
- **ES-6 channels** are in volts through `es6-cal.json`. These are *loaded* readings: the ES-6 loads EG2 OUT by 0.7 %
  (notes.md), and the other outputs were not checked.
- **Which take is used:** a file is void if a correction row's `valid_as` starts with "none", and of the rest, the
  last row for a stage wins. In this area that means CHK-open-r2 (CHK-open.wav is void) and VCO1-tri-32-r2
  (the first VCO1-tri-32 is superseded; it is used below only as a repeat).

## Pitch and tracking

**The SCALE takes** play MIDI 24, 36, 48, 60, 72, 84 and 88 for 1.2 s each. Each note is windowed by its own
KBD TRIG gate, and the analysis skips the first 0.4 s after the gate.

**VCO 1 saw 8' (VCO1-saw-8) and VCO 2 saw 8' (VCO2-saw-8, PITCH at its centre):**

| MIDI | VCO1 Hz | re A440 | @60 | VCO2 Hz | re A440 | @60 | VCO2 − VCO1 (cents) | KBD CV OUT (V) |
|---|---|---|---|---|---|---|---|---|
| 24 | 32.246 | -24.4 | -12.5 | 31.423 | -69.1 | -20.6 | -44.8 | 0.2478 |
| 36 | 64.759 | -17.2 | -5.4 | 63.303 | -56.6 | -8.0 | -39.4 | 0.4980 |
| 48 | 129.794 | -13.5 | -1.7 | 127.031 | -50.8 | -2.2 | -37.3 | 0.9982 |
| 60 | 259.844 | -11.8 | +0.0 | 254.387 | -48.6 | +0.0 | -36.7 | 1.9980 |
| 72 | 520.086 | -10.5 | +1.3 | 509.115 | -47.4 | +1.2 | -36.9 | 3.9986 |
| 84 | 1040.42 | -10.1 | +1.7 | 1018.10 | -47.6 | +0.9 | -37.5 | 7.9993 |
| 88 | 1310.98 | -9.9 | +1.9 | 1282.73 | -47.6 | +0.9 | -37.7 | 10.0799 |

**Octave sizes, in cents per 12 semitones.** The last column is the 84–88 interval scaled up by 3. The two stretch
columns are the slope of a straight line through log f, in cents per octave, minus 1200.

| take | 24-36 | 36-48 | 48-60 | 60-72 | 72-84 | 84-88 | stretch 36-84 | stretch 24-88 |
|---|---|---|---|---|---|---|---|---|
| VCO1-saw-32 | 1224.0 | 1211.9 | 1206.4 | 1203.6 | 1202.1 | 1201.9 | +5.79 | +7.98 |
| VCO1-tri-32 | 1223.1 | 1212.0 | 1206.1 | 1203.8 | 1202.0 | 1201.5 | +5.78 | +7.86 |
| VCO1-saw-8 | 1207.2 | 1203.7 | 1201.7 | 1201.3 | 1200.4 | 1200.5 | +1.73 | +2.38 |
| VCO1-pulse-8 | 1207.5 | 1203.6 | 1201.8 | 1201.4 | 1200.5 | 1200.5 | +1.78 | +2.46 |
| VCO1-saw-4 | 1204.4 | 1202.2 | 1200.8 | 1200.8 | 1199.9 | 1200.0 | +0.88 | +1.30 |
| VCO1-tri-4 | 1204.3 | 1202.2 | 1200.7 | 1200.7 | 1200.0 | 1199.7 | +0.86 | +1.27 |
| VCO2-saw-8 | 1212.5 | 1205.8 | 1202.2 | 1201.2 | 1199.8 | 1200.0 | +2.13 | +3.39 |
| VCO2-square-8 | 1212.5 | 1206.1 | 1202.2 | 1201.0 | 1199.8 | 1199.7 | +2.16 | +3.41 |
| VCO2-pulse-8 | 1212.5 | 1205.9 | 1202.4 | 1201.0 | 1199.8 | 1199.7 | +2.18 | +3.42 |
| VCO2-saw-4 | 1210.2 | 1204.5 | 1201.3 | 1200.6 | 1199.3 | 1199.3 | +1.36 | +2.43 |
| VCO2-saw-2 | 1208.9 | 1203.8 | 1200.8 | 1200.2 | 1198.8 | 1198.4 | +0.80 | +1.75 |

### The keyboard CV

KBD CV OUT is Hz/V, and every SCALE take agrees with every other to within 0.55 mV per note (`kbd_cv`).

**Fit against the nominal law** (1 V at MIDI 48, so 0.25 V at 24, 2 V at 60 and 8 V at 84):
- The CV is **gain × 1.00024 with an offset of −2.28 mV**.
- The residual is 0.4 mV or less at every note.
- In cents, the offset alone puts MIDI 24 at −13.6 cents and MIDI 36 at −5.4 cents relative to MIDI 60, and the top
  notes at +1.1 to +1.8 cents.

**VCO 1 follows the CV as measured almost exactly.** At 8', f/V is 130.00–130.07 Hz/V at every note. A fit of
f = kV + c gives:
- k = 130.05 Hz/V, c = −0.009 Hz, worst residual 0.5 cents (`hz_per_volt`).

**So nearly all of VCO 1's "stretched low end" at 8' sits in the CV, not in the oscillator.** One caveat: the
meter that anchors the ES-6's zero reads in 10 mV steps. A CV offset of −2.3 mV and a VCO intercept of
−0.30 Hz at 8' therefore cannot be told apart. They sound identical at 8'.

**What is left belongs to the footage and the oscillator:**

| take | k (Hz/V) | c (Hz) | worst residual (cents) |
|---|---|---|---|
| VCO1-saw-32 | 32.494 | -0.156 | 1.07 |
| VCO1-saw-8 | 130.049 | -0.009 | 0.52 |
| VCO1-saw-4 | 260.101 | +0.285 | 0.31 |
| VCO2-saw-8 | 127.337 | -0.119 | 0.96 |
| VCO2-saw-4 | 254.541 | -0.026 | 1.41 |
| VCO2-saw-2 | 508.703 | +0.209 | 1.95 |

**At 32', VCO 1 has a footage-dependent offset of −0.16 Hz.** That is −35 cents at MIDI 24 (7.90 Hz) compared
with a quarter of 8', and −5.5 cents at MIDI 60 (`scale_ratios`). At 4' the offset is +0.28 Hz.

**VCO 2 bows the other way at the top**: −1.0 to −2.0 cents at MIDI 88 (8' to 2'). VCO 2's 2' is 3.0 cents flat
of four times its 8' at MIDI 88, and +6.7 cents sharp at MIDI 24.

### VCO 2 against VCO 1

With PITCH and MASTER TUNE at their centres, VCO 2 sits **36.7 cents** under VCO 1 at MIDI 60:
- 37–38 cents under from MIDI 48 to 88.
- 39.4 cents under at 36, and 44.8 cents under at 24, where VCO 2's bottom is flatter.

The WAVE switch doesn't move the pitch:
- VCO 2's square and pulse are within 0.3 cents of its saw.
- VCO 1's pulse is within 0.6 cents of its saw, and its triangle (4') within 0.3 cents of its saw (4').

**Repeat:** VCO1-tri-32-r2 against the superseded VCO1-tri-32, two minutes apart, agrees within 0.20 cents at
MIDI 36–84.

### Against 2026-11-06 (oscillators.json; the same notes, the same method for pitch)

- **VCO 1** is unchanged: saw 8' within +0.44 cents at MIDI 36, and −0.08 to +0.15 cents at 48–72.
- **VCO 2** is **2.3 to 5.8 cents flatter** than on 2026-11-06 (saw: −5.8, −4.0, −3.2 and −2.7 cents at MIDI 36,
  48, 60 and 72; square and pulse the same). The first report had VCO 2 33–35 cents under VCO 1; this session has
  37–39 cents.
  - The difference varies with the note, so it isn't just a slightly different PITCH setting (a pure PITCH offset
    would be the same number of cents everywhere).
  - VCO 2's low end has moved by a few cents. The emulation should take VCO 2's offset as about 37 cents with a
    ±3 cent uncertainty between sessions.

**The open take** is the home panel at MIDI 60, the 2026-11-06 FMARK program. It was re-measured here with this
section's code, from 2026-11-06's own audio (F1-HP00-pk0, `capture-receipts/20261106-233407-329027.json`):

| | f0 (Hz) | re A440 | rms (dBFS) | h2..h10 change |
|---|---|---|---|---|
| 2026-11-06 F1-HP00-pk0 | 259.841 | -11.85 | -28.40 | |
| CHK-open-r2 (13:58) | 259.856 | -11.75 | -28.74 | within 0.015 dB |
| CHK-open-end (16:56) | 259.831 | -11.92 | -28.60 | within 0.03 dB of r2 |

- **The rig and the unit are as they were on 2026-11-06:**
  - Pitch is +0.10 cents.
  - Level is −0.34 dB. That is within a hand-set VOLUME and LEVEL 5, and the interface trim was left alone.
  - The saw's shape is identical.
- **Drift over the session's three hours** (CHK-open-end against CHK-open-r2): −0.17 cents, +0.14 dB, and harmonics
  within 0.03 dB. The MG drifted by −0.3 % an hour (see "The MG" below).

## Waveforms

**Harmonics 2–10, in dB relative to the fundamental:**

| take | MIDI | Hz | h2 | h3 | h4 | h5 | h6 | h7 | h8 | h9 | h10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| VCO1-saw-8 | 48 | 129.8 | -5.8 | -9.3 | -11.8 | -13.8 | -15.4 | -16.7 | -17.9 | -18.9 | -19.9 |
| VCO1-saw-8 | 60 | 259.8 | -6.0 | -9.6 | -12.1 | -14.1 | -15.7 | -17.1 | -18.3 | -19.4 | -20.3 |
| VCO1-tri-32 | 72 | 129.8 | -25.0 | -21.0 | -31.3 | -31.9 | -35.9 | -39.1 | -40.0 | -43.9 | -43.7 |
| VCO1-tri-4 | 48 | 259.9 | -25.4 | -21.3 | -31.8 | -32.4 | -36.7 | -40.0 | -40.9 | -45.4 | -44.3 |
| VCO1-pulse-8 (PW 5) | 48 | 129.8 | -2.3 | -7.5 | -21.3 | -16.5 | -12.3 | -13.8 | -21.6 | -26.6 | -17.8 |
| VCO2-saw-8 | 60 | 254.4 | -6.0 | -9.6 | -12.1 | -14.1 | -15.7 | -17.1 | -18.3 | -19.3 | -20.3 |
| VCO2-square-8 | 60 | 254.4 | -45.9 | -9.5 | -46.2 | -14.1 | -46.1 | -17.1 | -46.2 | -19.3 | -46.3 |
| VCO2-pulse-8 | 48 | 127.0 | +0.1 | -0.1 | -0.4 | -0.8 | -1.4 | -2.1 | -2.9 | -3.9 | -5.1 |
| VCO2-pulse-8 | 60 | 254.4 | -0.1 | -0.4 | -0.7 | -1.2 | -1.8 | -2.5 | -3.4 | -4.3 | -5.5 |

**Against 2026-11-06**, at the same notes:
- The saws (both VCOs) agree within 0.05 dB to the 10th harmonic.
- VCO 2's pulse agrees within 0.14 dB.
- VCO 2's square agrees within 0.6 dB, in its odd harmonics and its −42 to −46 dB even ones.
- VCO 1's pulse differs by 0.5–0.8 dB at h2–h6 (1.4 dB at h9): PW 5 was set by hand both times. Its duty is now
  23.2 % at MIDI 48, against "about 22 %" in the first report.
- The triangle was taken at 8' on 2026-11-06 and at 32' and 4' here. At equal pitch (8' MIDI 36/48/60/72 =
  32' MIDI 60/72 and 4' MIDI 48/60) it agrees within 0.3 dB to the 10th harmonic.

**Saws.**
- At 130–520 Hz the saw is 1/n within 0.3 dB to the 10th harmonic. The reset is a rising edge in the recorded
  polarity.
- The deficit at the top (−3.7 dB at h10 for MIDI 84, 10.4 kHz; −8.4 dB at h9 for 4' MIDI 84, 18.7 kHz) is the
  same for both VCOs at the same frequency. It is the open path and the reset, not one VCO.
- At 65 Hz and below every harmonic reads +1 dB or more. That is the fundamental lost to the high-pass, not a
  waveshape.

**The triangle's shape depends on frequency, not on the key or the footage.**
- 32' MIDI 72 and 4' MIDI 36, both 129.8 Hz, give h2 −25.0 and h3 −21.0/−21.0.
- h2 runs at −23.5 dB (65 Hz), −25.0 (130 Hz), −25.4 (260 Hz), −25.9 (1.04 kHz) and −27.0 dB (2.6 kHz): the
  shaper's slight asymmetry, as on 2026-11-06.
- The odd harmonics fall faster than 1/n² as the pitch rises. Relative to 1/n², h3/h5/h7 are −1.9/−3.9/−5.4 dB at
  130 Hz, −2.6/−5.6/−8.4 at 1.04 kHz, and −4.3/−9.6/−14.5 at 2.6 kHz.
- At 2.6 kHz this is a steeper loss than the saw's at the same harmonic frequencies, so it is the shaper rounding
  its corners. This is the reference for D120's open item: the triangle at C-3/C-4 (1.18 and 2.75 dB from
  ngspice). See VCO1-tri-4, MIDI 72–88.

**Pulse duty against pitch** (an ideal pulse fitted to the harmonics; the narrow part, as a percentage):

| take | 24 | 36 | 48 | 60 | 72 | 84 | 88 | fit, 48-88 |
|---|---|---|---|---|---|---|---|---|
| VCO1-pulse-8 (PW 5) | 22.83 | 23.04 | 23.22 | 23.40 | 23.60 | 24.04 | 24.20 | 23.16 % + f × 8.2 µs |
| VCO2-pulse-8 | 6.60 | 5.97 | 5.72 | 5.68 | 6.25 | 7.61 | 8.25 | 5.22 % + f × 23.3 µs |
| VCO2-square-8 | 48.6 | 49.3 | 49.8 | 49.8 | 49.5 | 49.2 | 49.0 | |

VCO 2's narrow pulse, in µs, is 2102, 944, 450, 223, 123, 75 and 64 at MIDI 24–88.

**Level relative to VCO 1's saw 8' at the same note** (all at LEVEL 5, the rms at MIDI 48/60/72), against
2026-11-06 in brackets:

| wave | this session | 2026-11-06 |
|---|---|---|
| VCO 1 triangle (4') | −1.9 to −2.0 dB | −2.2 |
| VCO 1 pulse | +0.1 dB | 0.0 |
| VCO 2 saw | +0.1 dB | 0.0 |
| VCO 2 square | +1.6 dB | +1.4 |
| VCO 2 pulse | −5.0 to −5.5 dB | −5.5 |

**VCO 1 NOISE** (VCO1-noise):
- Noise through the voice is 6.8 dB under the saw (CHK-open-r2).
- It is flat within −0.7 dB/oct from 100 Hz to 10 kHz on the main audio.

### Ring, sync and FM switch

**VCO 2's PITCH**, read from the ring and FM takes (VCO 2's own frequency, as a ratio of its PITCH-centre
frequency at the same note):

| PITCH | MIDI 24 | MIDI 60 | MIDI 88 | cents at 60 |
|---|---|---|---|---|
| +2 (RING-p2) | ×1.996 | ×1.997 | ×1.995 | +1198 |
| +3 (FMSW-p3) | ×2.948 | ×2.945 | ×2.938 | +1870 |
| +5 (RING-p5) | ×4.958 | ×4.951 | ×4.929 | +2769 |

- PITCH acts as a ratio, the same from note to note to within 0.6 %, sagging slightly at the top as VCO 2 itself
  does. That means it sums into the exponential converter.
- **Three hand-set marks give +12.0, +18.7 and +27.7 semitones.** The range is far wider than an octave each way.
- Whether the step from +2 to +3 (6.7 semitones) and from +3 to +5 (4.5 semitones a mark) is the dial's law or its
  setting can't be told from three points.

**The ring** (RING-p5, MIDI 60; f2 = VCO 2, 1259.4 Hz; f1 = VCO 1, 259.8 Hz). Lines in dB relative to f2:

| k | 0 | ±1 | ±2 | ±3 | ±4 |
|---|---|---|---|---|---|
| f2 ± k·f1 | 0.0 | -1.8 | -4.4/-4.5 | -9.8/-10.0 | -25.3/-25.4 |
| 3·f2 ± k·f1 | -10.1 | -11.9/-12.0 | -14.4/-14.7 | -19.8/-20.3 | -35.3/-35.9 |

- f1 itself is at −27 dB and 2·f2 at −26 dB.
- **It is not a balanced, suppressed-carrier multiplier.** VCO 2's square-like odd series (3·f2 at −10 dB) carries
  symmetric sidebands at every multiple of f1, even and odd, around a full-strength carrier.
- The same pattern holds at MIDI 48 and 72, and at PITCH +2.
- **The ring ignores VCO 1's WAVE switch:** RING-p5 against RING-p5-vco1pulse agree within 0.2–0.7 dB per line at
  MIDI 48–88 (1.7–1.8 dB at 24–36, where the lines crowd together), and their rms within 0.01 dB.

**Sync** (SYNC-p3):
- The output is at VCO 1's pitch, +0.2 to +0.5 cents from VCO1-saw-8.
- Its strongest line is the 3rd harmonic at every note, since VCO 2 at PITCH +3 runs at about 2.95 times.

**FM switch** (FMSW-p3, FM ON, FM MG and FM EG1 both 0):
- **No FM is visible.** The output is a clean saw at ×2.945, within 0.6 dB of 1/n to the 10th harmonic at
  MIDI 48, with no sidebands.
- There is no FM-OFF take at PITCH +3, so a static pitch shift from the switch can't be ruled out.

## Pulse width

**At each PW mark** (PW-00..10, VCO 1 pulse, MIDI 48):

| mark | narrow duty % | high share (time) % | fit rms dB | fundamental re mark 0 | expected from the duty | rms dBFS |
|---|---|---|---|---|---|---|
| 0 | 49.8 | 50.2 | 0.55 | 0.00 | 0.00 | -27.4 |
| 1 | 47.2 | 52.8 | 0.23 | -0.02 | -0.03 | -27.4 |
| 2 | 40.6 | 59.4 | 0.22 | -0.37 | -0.38 | -27.5 |
| 3 | 34.8 | 65.2 | 0.28 | -1.01 | -1.03 | -27.7 |
| 4 | 28.5 | 71.5 | 0.38 | -2.12 | -2.16 | -28.2 |
| 5 | 23.0 | 77.0 | 0.25 | -3.55 | -3.61 | -28.8 |
| 6 | 17.2 | 82.8 | 0.29 | -5.70 | -5.77 | -29.7 |
| 7 | 11.4 | 88.6 | 0.28 | -9.00 | -9.10 | -31.1 |
| 8 | 5.4 | 94.5 | 0.25 | -15.32 | -15.47 | -34.2 |
| 9 | (no pulse) | | | -50.7 | | -62.2 |
| 10 | (no pulse) | | | -51.7 | | -62.1 |

**These confirm notes.md's quick numbers** (50.1, 52.8 … 94.5 % high, and silence at 9 and 10).

**The law is a straight line from mark 2 to 8:**
- Narrow duty = 52.2 % − 5.85 % × mark, within 0.4 points.
- Mark 1 is on the same line within a point. Mark 0 is held at a square.
- The line reaches zero at **mark 8.93**, so marks 9 and 10 have no pulse.
- The fundamental falls exactly as an ideal pulse of that duty would (within 0.15 dB), so the pulse's amplitude
  doesn't change with PW.
- What remains at 9 and 10 is the VCA's opening noise, a low-frequency step and a 1 kHz line, about 10 dB over the
  closed floor. VCO 1's line is 50 dB under mark 0.

**Mapped onto the drawn circuit's PW travel**, using the 2026-11-06 report's drawn duties: square-ish 46.3 % at 0,
30 % at 0.30, 17 % at 0.50 and 2 % at 0.75. Interpolating linearly, the marks fall at these travels:

| mark | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|
| travel | 0.11 | 0.21 | 0.32 | 0.41 | 0.50 | 0.59 | 0.69 |

- That is about 0.098 per mark, with mark 1 above the drawn maximum (47.2 % against the drawing's 46.3 % at
  travel 0).
- It agrees with the first report's match of PW 5 to travel 0.43–0.45.
- The drawn circuit gives a narrower narrowest-duty than 50 % at travel 0, and keeps a pulse well past travel 0.75.
  The K-2's is a true square at mark 0 and is gone by mark 8.9.

**PWM IN** (PWM-ramp: ES-3 out 2, 0 to +5.03 V at the jack over 1–9 s, PW knob 0, MIDI 48):
- **The duty did not move: 49.79 % throughout**, a spread of 0.011 points and a slope of −0.0002 % per volt.
- ES-3 out 2 isn't recorded on any input, so the ramp's presence can't be checked inside this take.
- **But PWM IN works in V5-pwm-wah**, 1.5 minutes later with no cable change (the ES-3 triangle at 0.6 Hz,
  0.5–3 V, PW knob 3):
  - VCO 1's harmonic ratios, fitted beside VCO 2's saw and folded on the triangle's phase, follow the triangle
    symmetrically.
  - h3 swings 12.8 dB, from −16.6 dB at 0.76 V to −29.4 dB at 2.77 V, approaching the 33 % null.
  - h2 rises from −18.1 to −10.7 dB.
- **The likeliest reading** is that, with a jack in PWM IN, the PW knob scales the external CV (or the
  narrow-pulse limit holds at knob 0). That is a K-2 departure from the drawing, which has no PWM jack.
- V5's filters colour the ratios, so V5 gives the direction (more volts, narrower pulse, at PW 3) but not a duty
  per volt.
- **One take would settle it:** the ramp at PW 5 and at PW 10.
- (stages23.py's PWMRAMP text says "ES-3 out 3 ramps". rec23.py's `es3_signal('ramp')` writes out 2, the PWM IN
  lead.)

## Portamento and the keyboard's logic

**On KBD CV OUT** (PORTA-mm: 48 → 72 at 3 s, 72 → 48 at 9 s). The exponential fit covers 10–95 % of the step, and
"resid" is its worst error as a share of the step:

| mark | up 5-90 % (ms) | up τ (ms) | resid % | down 5-90 % (ms) | down τ (ms) |
|---|---|---|---|---|---|
| 0 | 1.2 | 0.5 | 24.5 | 1.2 | 0.5 |
| 1 | 19.9 | 8.8 | 0.30 | 19.3 | 8.6 |
| 2 | 56.9 | 25.3 | 0.14 | 57.1 | 25.4 |
| 3 | 89.6 | 39.8 | 0.13 | 89.6 | 39.9 |
| 4 | 122.8 | 54.6 | 0.11 | 122.7 | 54.5 |
| 5 | 138.8 | 61.7 | 0.11 | 138.8 | 61.7 |
| 6 | 167.0 | 74.2 | 0.14 | 167.0 | 74.2 |
| 7 | 394.2 | 175.2 | 0.13 | 394.0 | 175.2 |
| 8 | 680.0 | 302.3 | 0.12 | 679.6 | 302.2 |
| 9 | 972.9 | 432.6 | 0.11 | 972.4 | 432.4 |
| 10 | 1065.2 | 473.6 | 0.12 | 1065.2 | 473.6 |

- **The glide is a single RC lag on the Hz/V voltage** from mark 1 up. The fit is within 0.3 % of the step,
  5–90 % divided by τ is 2.249 (ln 19 = 2.251 for a true exponential), and up and down agree within 0.5 %.
- Because the lag acts on Hz/V volts, the glide in *pitch* is not exponential: it covers most of its cents early.
- Mark 0 is a 1.2 ms slew, not an RC.
- **The audio follows the CV.** In PORTA-07 the VCO's pitch in 30 ms frames matches f = 130.0 Hz/V × CV within
  0.6 cents (median), and 5 cents in the fastest first frame.
- This confirms D120's first-order glide for the real-time path. The time constants per mark are above.
- **The dial law has a knee between marks 6 and 7**, like the LEVEL pots (see "The mixer" below): τ grows by
  about 13 ms a mark from 1 to 6, then by 101–130 ms a mark from 6 to 9, and by only 41 ms from 9 to 10.

**Keyboard logic** (KBD-hold, EG1 and EG2 RELEASE 5):
- **Last-note priority with memory.** 60 pressed over a held 48 moves the CV to 60 at 2.52 s. Releasing 60 at
  4.52 s returns it to 48.
- **Single trigger.** The gate stays low from 0.52 to 6.52 s through the added note, and from 11.02 to 13.02 s
  through the legato 60 → 64. Neither EG restarts.
- **The CV holds after release.** It stays at 48 through the release from 6.5 to 8.5 s, and at 64 after 13 s.
- A tapped 72 (8.52–9.02 s) retriggers both envelopes from their release levels.
- In the PORTA takes, MIDI sends note-off and then note-on at the same instant. That gives a **0.96 ms gate gap**
  at each key change, which the EG section should treat as a retrigger.

## The mixer

**LEVEL pots** (open filters, MIDI 60, 1–4 s). Level is the fundamental by least squares, relative to mark 10.
Mark 5 of VCO 1 is CHK-open-r2.

| mark | VCO 1 (dB) | VCO 1 amplitude | VCO 2 (dB) | VCO 2 amplitude | VCO 1 h2-h6 vs mark 5 (h3) |
|---|---|---|---|---|---|
| 0 | -66.6 | 0.0005 | -66.3 | 0.0005 | (noise) |
| 1 | -34.5 | 0.0188 | -34.7 | 0.0184 | +0.01 |
| 2 | -24.1 | 0.0624 | -23.9 | 0.0642 | +0.04 |
| 3 | -19.4 | 0.1077 | -19.1 | 0.1103 | +0.03 |
| 4 | -16.5 | 0.1504 | -16.3 | 0.1524 | +0.01 |
| 5 | -14.6 | 0.1871 | -14.4 | 0.1899 | 0.00 |
| 6 | -13.1 | 0.2221 | -12.9 | 0.2258 | -0.02 |
| 7 | -7.0 | 0.4490 | -7.2 | 0.4380 | -0.15 |
| 8 | -3.3 | 0.6819 | -3.5 | 0.6712 | -0.36 |
| 9 | -0.6 | 0.9364 | -0.8 | 0.9090 | -0.67 |
| 10 | 0.0 | 1.0000 | 0.0 | 1.0000 | -0.76 |

- **Both pots follow the same two-slope law, within 0.3 dB of each other:**
  - Amplitude rises by about 0.04 a mark from 1 to 6 (0.22 at mark 6).
  - Then by 0.23–0.25 a mark from 6 to 9.
  - Then only 0.06 from 9 to 10.
  - That is the shape of a two-segment "A" (audio) taper with its knee between marks 6 and 7, and the travel
    nearly used up by mark 9. It matches the plan's "VR13 drawn A taper" and gives the scale the PEAK and drive
    analyses need.
  - **Mark 5 is −14.6 dB, not −6 dB.**
- **From mark 7 up, every harmonic h2–h6 drops by the same amount relative to the fundamental**: 0.15 dB at 7,
  0.36 at 8 and 0.76 dB at 10.
  - The drop is the same at every harmonic, so it isn't a low-pass. It is a mild saturation after the mixer at the
    loudest settings.
  - Peaks are at −9.5 dBFS on the interface, so the interface isn't clipping.
- At mark 0, VCO 1's line is 66.6 dB under mark 10. The rest of the −62 dBFS during the note is the gate's own
  noise, a low-frequency step and the 1 kHz line seen at PW 9 and 10.
- **VCO 2 against VCO 1 at the same mark is within ±0.4 dB at every mark** (+0.03 dB at 5). The saws are equal, as
  on 2026-11-06.
- MIX-both-5's rms is 0.17 dB under the sum of the two powers (the two saws beat).

## The MG

**MG FREQ.** Read from the EG-AR-mm takes (MG FREQ = mm, WAVE 5): the frequency from the square's rising edges, and
levels from the triangle (A6) and square (B5), in volts.

| mark | Hz | triangle p-p (V) | triangle mean (V) | square high (V) | square duty | triangle rise share | cycles |
|---|---|---|---|---|---|---|---|
| 0 | 0.0930 | 5.215 | -0.062 | 4.941 | 0.385 | 0.615 | 2 |
| 1 | 0.9694 | 5.216 | -0.063 | 4.940 | 0.476 | 0.524 | 28 |
| 2 | 3.277 | 5.217 | -0.063 | 4.940 | 0.483 | 0.516 | 97 |
| 3 | 5.757 | 5.218 | -0.063 | 4.940 | 0.485 | 0.515 | 102 |
| 4 | 7.911 | 5.225 | -0.063 | 4.940 | 0.486 | 0.515 | 142 |
| 5 | 10.077 | 5.218 | -0.063 | 4.940 | 0.486 | 0.514 | 180 |
| 6 | 12.084 | 5.220 | -0.062 | 4.939 | 0.486 | 0.514 | 216 |
| 7 | 14.262 | 5.228 | -0.061 | 4.939 | 0.487 | 0.513 | 783 |
| 8 | 16.608 | 5.219 | -0.059 | 4.938 | 0.487 | 0.513 | 912 |
| 9 | 18.901 | 5.222 | -0.055 | 4.938 | 0.488 | 0.512 | 1039 |
| 10 | 20.505 | 5.238 | -0.050 | 4.937 | 0.489 | 0.510 | 1126 |

- **The triangle** runs from −2.674 to +2.545 V: 5.22 V p-p and −0.06 V DC, at every mark.
- **The square** is unipolar: 0.005 V to 4.94 V. It rises at the triangle's peak, so it is high while the triangle
  falls.
- **The frequency law is not exponential.** From mark 2 to 9 it is nearly linear in Hz: 2.20 Hz a mark, within
  0.15 Hz. It falls steeply below mark 2 (3.38 and 1.76 octaves for the first two marks) and flattens from 9 to 10.
- Mark 0 rests on two cycles of a 30 s take. Its asymmetry (rise share 0.62) is unconfirmed.

**MG WAVE.** Read from the EG2-decay-mm takes (WAVE = mm, MG FREQ 5):

| mark | Hz | triangle rise share | square duty | h2 | h3 | h4 | h5 |
|---|---|---|---|---|---|---|---|
| 0 | 10.87 | 0.013 | 0.987 | -6.0 | -9.6 | -12.1 | -14.1 |
| 1 | 10.47 | 0.070 | 0.930 | -6.3 | -10.2 | -13.3 | -16.0 |
| 2 | 10.27 | 0.186 | 0.814 | -7.6 | -14.1 | -21.8 | -35.7 |
| 3 | 10.24 | 0.298 | 0.702 | -10.6 | -26.9 | -27.1 | -26.1 |
| 4 | 10.23 | 0.411 | 0.589 | -17.2 | -22.2 | -24.6 | -43.0 |
| 5 | 10.14 | 0.510 | 0.490 | -35.9 | -19.1 | -42.0 | -28.1 |
| 6 | 10.14 | 0.606 | 0.394 | -15.7 | -24.0 | -23.8 | -47.4 |
| 7 | 10.05 | 0.710 | 0.290 | -10.3 | -25.0 | -28.4 | -26.0 |
| 8 | 10.12 | 0.827 | 0.173 | -7.4 | -13.5 | -20.3 | -30.3 |
| 9 | 10.06 | 0.928 | 0.072 | -6.3 | -10.2 | -13.2 | -15.9 |
| 10 | 10.47 | 0.988 | 0.012 | -6.0 | -9.6 | -12.1 | -14.1 |

- **WAVE morphs the triangle** from a falling ramp (mark 0) through a triangle (mark 5) to a rising ramp (mark 10),
  with the rise share almost linear at about 0.1 a mark. The square's duty is one minus the rise share, and the
  amplitude doesn't change.
- **WAVE moves the frequency**: 10.87 Hz at 0, 10.14 at 5 and 10.47 at 10. That is up to 7 % faster at the ends.
- V2-lead (FREQ 6) runs at 12.08 Hz, and V5 (FREQ 4, WAVE 3) at 8.18 Hz with a rise share of 0.31. Both are
  consistent with the tables.

**The MG over the session:** 187 home-panel takes (FREQ 5, WAVE 5) give 10.13 ± 0.03 Hz (range 10.10–10.21). The
drift is −0.030 Hz an hour over 3.07 h.

## Noise

**From WHITE (B3) and PINK (B4)**, using the first 4 s of all 211 valid takes:

| | WHITE | PINK |
|---|---|---|
| rms | 0.472 V (-6.5 dBV), take to take ±0.4 % (0.464–0.476) | 0.589 V (-4.6 dBV), ±1.9 % (0.554–0.614) |
| DC | -1.8 mV | +20.6 mV |
| slope, 100 Hz-10 kHz | -0.03 dB/oct (20-200 Hz: +0.6) | -5.97 dB/oct (20-200 Hz: -4.1; 5-20 kHz: -6.1) |
| density | 9.7e-6 V²/Hz (3.1 mV/√Hz), flat | 1.06e-3 V²/Hz at 100 Hz, 1.27e-5 at 1 kHz |
| distribution (CHK-open-r2) | kurtosis 3.09, crest 14.0 dB (Gaussian) | kurtosis 3.16, crest 12.9 dB |

- **"PINK" is not −3 dB/oct.** It is WHITE through a single pole: the ratio of the mean spectra fits
  g / (1 + (f/f_c)²) with **f_c = 38.6 Hz** and +29.6 dB below f_c, within 0.4 dB from 5 Hz to 20 kHz (0.09 dB rms).
- PINK's 4 s rms varies more from take to take only because its power is concentrated below 100 Hz.
- **Both are steady over the session.** WHITE's per-take slope varies by 0.017 dB/oct.

## The voices (reference only)

From the main audio:
- **Pitch** is by harmonic sum per phrase note.
- **Cents** are relative to 12-TET at the nearest octave of the note.
- **The centroid** is the spectral centroid over the whole note.

| voice | gates / notes | rms / peak (dBFS) | centroid (Hz) | per note |
|---|---|---|---|---|
| V1-bass | 9 / 9 | -27.6 / -11.2 | 119 | VCO 1 16' f0 32.2 Hz at MIDI 36 (-25 cents), 64.9 at 48 (-13); centroid 100-230 Hz |
| V2-lead | 2 / 6 | -28.2 / -16.2 | 575 | -11.6 to -12.9 cents at every note; legato notes don't retrigger (2 gates); centroid 546-626 Hz |
| V3-sync | 3 / 3 | -28.1 / -20.6 | 1348 | centroid rises 925 → 1259 → 1543 Hz with the note (EG1 sweeps the sync); harmonic-sum f0 unreliable here |
| V4-ring | 4 / 4 | -36.9 / -24.3 | 2073 | strongest periodicity at 742/1112/1485/2223 Hz (the ring's sum line); centroid 1124-2292 Hz |
| V5-pwm-wah | 1 / 1 | -18.0 / -9.9 | 154 | 129.8 Hz (-13.6 cents); MG 8.18 Hz sweeping LP; PWM active (see "Pulse width") |
| V6-noise-perc | 18 / 18 | -25.4 / -8.7 | 4330 | 16 hits plus 2, -21.0 to -22.3 dBFS rms each; centroid 4.7-5.2 kHz |

## Surprises and possible data problems

1. **PWM-ramp shows no PWM at all.** V5 shows that PWM IN works at PW 3. The take was the right panel per its
   picture; the likeliest cause is that the knob scales the jack (see "Pulse width"). Until a take at PW 5 or 10
   settles it, the emulation can't be given a PWM-IN-volts-to-duty law.
2. **The low-end "stretch" sits in the KBD CV** (−2.3 mV offset), not in VCO 1 at 8'. The ES-6 zero is only good to
   a few mV, so read it as "CV offset or the equivalent VCO intercept".
3. **VCO 2 is 2–6 cents flatter than on 2026-11-06**, by an amount that depends on the note. VCO 1 matches to
   0.4 cents.
4. **The LEVEL and PORTAMENTO dials both have a knee between marks 6 and 7.** They are two-slope tapers, not
   smooth laws.
5. **The MG's frequency is nearly linear in Hz** from mark 2 to 9, and MG WAVE moves it by up to 7 %.
6. **PINK is a 38.6 Hz one-pole low-pass of white** (−6 dB/oct), not a −3 dB/oct pink.
7. **The FM switch** at FM MG and FM EG1 0 produced no visible FM.
8. **The ring is unbalanced**: a full carrier at VCO 2's frequency, with sidebands at every multiple of VCO 1.
9. **A 1004 Hz line** appears in the gated residuals (LEVEL 0, PW 9 and 10), inside a residual of −62 dBFS rms. It
   may be crosstalk in the rig; it is far below every measured signal.

## What it implies for the emulation (plan docs and decisions)

- **D89/D94, VCO 2's pulse (clone session 3, row 1).**
  - The clone's pulse is 5.7 % wide at 127–254 Hz and widens with pitch: **duty = 5.22 % + f × 23.3 µs** (450 µs
    at 127 Hz, 64 µs at 1283 Hz; 6.25 % at 509 Hz).
  - The approved R69 = 20 kΩ option gives 4.8 % at about 500 Hz in the circuit. It is about 1.4 points too narrow
    there, and a static threshold alone doesn't explain the pitch-proportional 23 µs.
  - The comparator's slew or the reset adds width. The option should be re-fitted against duty at two or more
    pitches (for example 48 and 84 from the table above), not one.
  - The internal probe readings in the plan (saw peak, threshold, comparator output) were not taken in this
    session.
- **D90, VCO 2's saw series resistor.** The saws are equal at LEVEL 5 (+0.1 dB) and at every LEVEL mark (±0.4 dB).
  This confirms the 100 kΩ option.
- **PW law (first report: "for a later session").** Settled:
  - The narrow duty is 52.2 − 5.85 × mark %, capped at a square, and gone at mark 8.9.
  - Marks 2–8 fall at drawn PW travel ≈ 0.098 × (mark − 0.9).
  - The pulse amplitude doesn't depend on PW.
  - VCO 1's pulse also widens slightly with pitch, by about 8.2 µs.
- **D120, the waveshapers.**
  - Use the triangle's frequency-dependent rounding (h3/h5/h7 relative to 1/n² at 130 Hz–2.6 kHz, above) as the
    reference for the 1.18/2.75 dB gap at C-3/C-4.
  - The saws need no change (1/n within 0.3 dB, as 2026-11-06).
- **D120, portamento.**
  - First-order is right: a single RC on the Hz/V CV, symmetric up and down.
  - Use τ per mark from the table. The dial has a two-slope law with its knee between 6 and 7.
  - Mark 0 is a 1.2 ms slew.
- **D119, the pitch path.** The clone's per-key pitch is a DAC, not a resistor chain:
  - KBD CV = 1.00024 × 2^((n−48)/12) V − 2.3 mV, with VCO 1 at 130.05 Hz/V (8').
  - Footage intercepts: 32' −0.16 Hz, 4' +0.28 Hz.
  - VCO 2 is about 37 cents flat at PITCH centre and bows −1 to −2 cents at MIDI 88.
  - It doesn't inform D14 (the original's seventeen- or eighteen-shunt divider), as the session-3 plan expected.
- **The mixer pots (session-2 plan: "LEVEL every mark … the pot's law").** Settled:
  - A two-slope A taper: amplitude 0.019, 0.062, 0.108, 0.150, 0.187, 0.222, 0.449, 0.682, 0.936 and 1.0 at
    marks 1–10.
  - The same for VCO 1 and VCO 2.
  - LEVEL 5 is 14.6 dB under LEVEL 10. That is the drive scale for the filters' PEAK and saturation analysis.
  - There is a uniform 0.76 dB harmonic compression at mark 10.
- **Keyboard logic for the event model D120 asks for:**
  - Last-note priority with memory, single trigger on legato, and CV held after release.
  - Non-overlapping MIDI notes give a 1 ms gate gap.
- **The MG and noise for D114's remainder:**
  - MG triangle ±2.6 V (−0.06 V DC), square 0/+4.94 V, high on the triangle's fall.
  - The frequency table per mark (nearly linear in Hz from 2 to 9), and the WAVE morph at about 0.1 rise share a
    mark, with its frequency shift.
  - WHITE: Gaussian, 0.472 V rms, flat.
  - PINK: WHITE through a 38.6 Hz single pole with 29.6 dB of gain below the corner, 0.589 V rms.
- **Still open:**
  - PWM IN's law (one or two takes).
  - The FM switch's action (a take with FM depth up, or FM OFF at the same PITCH).
  - VCO 2 PITCH's dial law (more marks).
  - MG FREQ mark 0's shape (a longer take).
  - The ES-6 absolute zero to better than about 5 mV. A meter with a 1 mV step at 0 V would settle whether the
    −2.3 mV is in the CV.

## How to reproduce

```
cd "session-2026-11-23/analysis/osc"
/tmp/ms20ui/venv/bin/python run_all.py            # all modules, about 9 minutes; writes results.json
/tmp/ms20ui/venv/bin/python run_all.py pw porta   # selected modules; the others are kept
/tmp/ms20ui/venv/bin/python tables.py             # the tables above, from results.json
```

The scripts read `takes/`, `manifest.jsonl`, `es6-cal.json`, `es3-meter.json` and `stages23.py`, plus, for the
comparisons, the 2026-11-06 capture project's receipts, tracks and media (the open take) and the first report's
`oscillators.json`. The path to `oscillators.json` is set as `PRIOR_DOCS` in `vco.py`; that comparison is skipped
if the file is missing. Nothing opens the audio device or sends MIDI.
