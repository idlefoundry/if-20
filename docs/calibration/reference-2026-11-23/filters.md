# The filters, session of 2026-11-23

What the K-2 MK II's high-pass and low-pass filters measured on 2026-11-23, in FILTER TYPE REV 1 (both filters) and REV 2 (low-pass only). This session has no REV 2 high-pass takes. Every number below comes from `results.json`, which `analyse.py` writes from the takes. The take names are given so each figure can be traced. The comparisons with 2026-11-06 use that session's report and its `filters.json` and `rev2_vs_rev1.json`.

## What was measured, and how

**Takes used.** The file chosen for each stage follows `rec23.py run()`'s rule. For the eight SW-LP takes recorded without the B2 timing copy, that means the -r2 files.

- **31 self-oscillation takes** (`SELF-LPmm`, `SELF-HPmm`, `R2-SELF-LPmm`). Each is at PEAK 10 with VCO 1 LEVEL 0 and MIDI 60 held from 1 s to 4 s. REV 1 mark 6 has no SELF take. For it, the quiet stretch between the two sweeps of `SW-LP06-pk10` and `SW-HP06-pk10` stands in (gate held, no drive).
- **54 known-input sweep takes** (`SW-…`, `R2-SW-…`). These are LP and HP at even CUTOFF marks, PEAK 0 and 7, plus PEAK 0 to 10 at CUTOFF 6. REV 2 has LP only.

**Method** (`ess.py`, `sweeps.py`, `selfosc.py`):

- **Deconvolution.** Each sweep is deconvolved against rec23's own drive signal (Farina's exponential-sweep method). This splits the response into its linear part and harmonics 2 to 5.
- **Alignment and scaling.** Every take is aligned on its own B2 copy. The latency was 12397.88 or 12398.88 samples, and once (`SW-LP06-pk9`) 12396.88. B2 is converted to volts with `es6-cal.json`. It is then scaled from ES-3 out 3 to out 1 with the meter's gains, so the filter's transfer function is in main FS per volt at EXT SIGNAL IN.
- **Convention, as on 2026-11-06.** A take's response R(f) is its transfer function divided by that of the open take of the same FILTER TYPE at the same drive level:
  - REV 1: the mean of `SW-LP10-pk0` and `SW-HP00-pk0`, which are the same panel and agree within 0.039 dB everywhere.
  - REV 2: `R2-SW-LP10-pk0`.
- **Usable data.** A point is used only where it stands 10 dB above the take's own noise floor. That floor comes from the take's sweep-free stretches, put through the same processing. The usable band is 25 Hz to 18 kHz.
- **Corners.** −3 dB is relative to the passband. The passband is R's median over an octave or more well away from the cutoff (at most 1/8 of the −3 dB frequency for LP, at least 8 times it for HP). −10 dB relative to the open take is also given, because that was 2026-11-06's corner.
- **Fitted models.** The LP is fitted with a 2-pole low-pass. The HP is fitted with a 2-pole having one zero at DC and one free zero, because its skirt is first order (below). Both fits use the complex response.
- **Self-oscillation.** Frequency comes from interpolated zero crossings of the band-passed signal over 1.5–3.8 s. Level is the band-passed rms in dBFS at main. Main is not voltage-calibrated, but it uses the same scale in every take.

**Figures:** `responses.png` (all sweep responses), `peak_law.png`, `dial_law.png`, `thd.png`, `open_path.png`.

**The open path itself** (`open_path.png`, `results.json` → `sweeps.open_path`). From EXT SIGNAL IN to main with HP 0, LP 10 and both PEAKs 0:

| | REV 1, 0.3 V | REV 1, 2 V | REV 2, 0.3 V | REV 2, 2 V |
|---|---|---|---|---|
| Mid-band gain, dBFS per V | −6.91 | −8.35 | −6.05 | −6.87 |
| −3 dB, low / high | 31.8 Hz / 9.45 kHz | 27.6 Hz / 10.2 kHz | 33.2 Hz / 10.6 kHz | 30.4 Hz / 11.0 kHz |
| THD at 1 kHz (k = 2..5) | −40.7 dB (all k2) | −23.5 dB (k2 −27.4, k3 −25.8) | −52.8 dB | −26.0 dB (k2 −29.1, k3 −29.1) |

The whole path loses 7 to 8 dB by 18 kHz and falls about 3 dB by 30 Hz in both types. That roll-off is outside the two filters, or common to both. Dividing by the open take removes it from every R(f).

At 2 V p-p the open path is already compressed: by 1.43 dB in REV 1 and 0.81 dB in REV 2. It also distorts at −23 to −26 dB. The 2 V level is a large signal for the K-2 even with the filters open.

## 1. Self-oscillation (PEAK 10)

`results.json` → `selfosc`, `dial_law`; `dial_law.png`. The level shown is the fundamental's rms in dBFS.

| CUTOFF | LP REV 1 | HP REV 1 | LP REV 2 | D87 build, ngspice LP / HP |
|---|---|---|---|---|
| 0 | 19.45 Hz, −5.2 | 19.87 Hz, −8.2 | 32.43 Hz, −12.6 | |
| 1 | 22.37, −5.1 | 25.59, −8.0 | 35.06, −12.3 | |
| 2 | 53.16, −5.1 | 57.36, −7.9 | 59.47, −11.1 | 52.54 / 48.10 |
| 3 | 132.4, −5.1 | 134.0, −7.9 | 119.9, −10.4 | |
| 4 | 319.9, −5.1 | 287.3, −7.9 | 268.6, −10.1 | 276.6 / 242.6 |
| 5 | 705.3, −5.2 | 598.7, −8.0 | 560.8, −10.0 | |
| 6 | 1535.9, −5.2 (SW-LP06-pk10 gap) | 1264.3, −8.0 (SW-HP06-pk10 gap) | 1147.8, −10.0 | 1523 / 1324 |
| 7 | 3510.9, −5.3 | 3046.9, −8.3 | 2465.1, −9.9 | |
| 8 | 8696.0, −5.5 | 8202.4, −10.0 | 5922.9, −10.0 | 8782 / 7650 |
| 9 | 22995, −6.8 (*) | 23050, −17.3 (*) | 11512.6, −10.2 | |
| 10 | nothing in band | nothing in band | 15417.8, −10.3 | |

(*) The tone lies above the 828ES's 21.8 kHz passband edge. The converter can't tell 23.0 kHz from 25.0 kHz aliased (48 kHz − f). The dial's trend from mark 8 allows either.

At marks 10 (`SELF-LP10`, `SELF-HP10`) the main audio holds only noise and the gate clicks, at −63 to −64 dBFS. The filter either oscillates above about 24 kHz, where the converter's filter removes it, or not at all; this data can't tell which.

**Every take oscillates, from mark 0 up, in both types.** There is no low-mark absence. The pitch is steady:

- **Spread:** 0.05 to 0.85 cent over 0.25 s pieces at marks 2 to 9, and 1.5 to 2.6 cent at marks 0 and 1.
- **Level** is flat across the dial. REV 1 LP holds −5.1 to −5.5 dBFS (marks 0–8), REV 1 HP −7.9 to −8.3 (0–7), and REV 2 −9.9 to −12.6.
- **Shape.** REV 1's oscillation is clipped asymmetrically: THD −16.4 dB, k3 −17.4 and k2 −25.5 dB (`SELF-LP05`). REV 2's is nearly symmetric: THD −28.2, k3 −28.2 and k2 −54 dB (`R2-SELF-LP05`).

**The dial's law.** These are cents per mark between neighbouring marks, from self-oscillation:

| | 0–1 | 1–2 | 2–3 | 3–4 | 4–5 | 5–6 | 6–7 | 7–8 | 5→8 | 2→8 fit |
|---|---|---|---|---|---|---|---|---|---|---|
| LP REV 1 | 242 | 1499 | 1579 | 1527 | 1369 | 1347 | 1431 | 1570 | **1450** | 1448 |
| HP REV 1 | 438 | 1397 | 1468 | 1321 | 1271 | 1294 | 1523 | 1714 | **1510** | 1399 |
| LP REV 2 | 135 | 915 | 1215 | 1396 | 1275 | 1240 | 1323 | 1518 | 1360 (6→8: 1420) | 1317 |

- **Marks 0 and 1 sit on a floor** near 20 Hz (REV 1) and 32 Hz (REV 2). Mark 1 adds only 2.4 to 4.4 semitones (REV 1).
- **From mark 2 to 8 the dial is close to exponential but not straight.** The LP is steep from 2 to 4 and flatter from 4 to 6. Mark 4 sits 117 cents above the 2–8 line.
- **The LP 4 point is not a misset knob.** Three separate panel settings put it in the same place:
  - this session's self-oscillation (`SELF-LP04`, 319.9 Hz);
  - this session's PEAK 7 peak (`SW-LP04-pk7`, 322 Hz);
  - 2026-11-06's −10 dB corner (366 Hz, against 381 Hz now).
- **The HP's dial bends upward**, steepening to 1714 cents per mark between 7 and 8.
- **REV 2 against REV 1 (LP)**, in cents: +885, +778, +194, −171, −302, −397, −504, −612, −665 at marks 0 to 8. REV 2 is lower from mark 3 up, and by more as the mark rises. 2026-11-06 found 417 to 513 cents at marks 6 to 8 from PEAK 7 peaks.

## 2. Small-signal response (0.3 V p-p)

`results.json` → `sweeps.takes.<take>.levels."0.3Vpp"`; `responses.png`.

**PEAK 0, low-pass REV 1.**

| Take | −3 dB (passband) | −10 dB (re open) | Slope, 2–8 × f3 | 2-pole fit fc, Q (rms) | 2026-11-06 −3 / −10 dB |
|---|---|---|---|---|---|
| SW-LP00-pk0 | below 25 Hz | below 25 Hz | | | |
| SW-LP02-pk0 | below 25 Hz | 60 Hz | | | |
| SW-LP04-pk0 | 140 Hz | 381 Hz | −7.7 dB/oct | 350 Hz, 0.34 (0.16 dB) | — / 366 Hz |
| SW-LP06-pk0 | 639 Hz | 1773 Hz | −7.4 | 2117 Hz, 0.26 (0.47 dB) | 642 / 1822 Hz |
| SW-LP08-pk0 | 3739 Hz | 13.9 kHz | −3.9 (to 18 kHz only) | Q at the fit's 0.05 floor (one pole in band) | 4022 / 14342 Hz |
| SW-LP10-pk0 | above 18 kHz | above 18 kHz | | | |

**PEAK 0, high-pass REV 1.**

| Take | −3 dB | −10 dB | Slope, f3/8–f3/2 | fit fc, Q, fz (rms) | 2026-11-06 −10 dB |
|---|---|---|---|---|---|
| SW-HP02-pk0 | 85 Hz | below 25 Hz | | 24 Hz, 0.17, 78 Hz (0.1 dB) | |
| SW-HP04-pk0 | 562 Hz | 99 Hz | +3.1 dB/oct | 185 Hz, 0.28, 211 Hz (0.23 dB) | |
| SW-HP06-pk0 | 2437 Hz | 471 Hz | +3.5 | 1150 Hz, 0.35, 1233 Hz (0.10 dB) | 497 Hz |
| SW-HP08-pk0 | 14.3 kHz | 2808 Hz | +3.6 | 7355 Hz, 0.36, 7867 Hz (0.03 dB) | |
| SW-HP10-pk0 | above 18 kHz | 9352 Hz | | | 9325 Hz |

**PEAK 0, low-pass REV 2.** −3 dB at 34, 175, 800 and 4529 Hz (marks 2, 4, 6, 8). The slope is −9.7 to −10.4 dB/oct, and the fitted Q is 0.36 to 0.50, higher than REV 1's 0.26 to 0.34. So at PEAK 0, REV 2's corner lies above REV 1's at the same mark, even though its oscillation lies below.

**At PEAK 0 neither filter is a sharp 2-pole.**

- **The REV 1 low-pass is two widely split poles.** With Q 0.26 at mark 6, they sit at about 0.27 and 3.7 times fc. So it falls at 6 to 8 dB/oct for two octaves past the corner. Its −3 dB point is 0.42 times the self-oscillation frequency: −1436 to −1518 cents at marks 4 to 8.
- **The high-pass has a first-order skirt.** It never falls faster than 6 dB/oct, and the phase stays near +80° through the stopband. Its −3 dB point lies about an octave above its self-oscillation (+1136 to +1161 cents at marks 4 and 6, +965 at mark 8). The fit needs a zero close to fc (fz ≈ 1.07 to 1.14 fc) and then matches within 0.03 to 0.23 dB.

**PEAK 7** (0.3 V p-p; the fit's Q; the peak relative to the passband):

| Mark | LP REV 1 | HP REV 1 | LP REV 2 |
|---|---|---|---|
| 0 | peak below 25 Hz; −3 dB 28 Hz | peak below 25 Hz (+13.4 dB at 25 Hz) | 32.0 Hz, 7.8 dB |
| 2 | 56.9 Hz, 11.8 dB, Q 4.3 | 59.5 Hz, 14.9 dB | 62.1 Hz, 9.7 dB, Q 3.3 |
| 4 | 322 Hz, 11.4 dB, Q 3.8 | 313 Hz, 13.0 dB, Q 3.3 | 271 Hz, 11.8 dB, Q 3.9 |
| 6 | 1467 Hz, 11.1 dB, Q 3.0 | 1345 Hz, 13.1 dB, Q 3.7 | 1199 Hz, 12.1 dB, Q 3.3 |
| 8 | 7948 Hz, 12.2 dB, Q 2.2 | 7722 Hz, 12.9 dB, Q 3.6 | 6041 Hz, 13.2 dB, Q 1.7 |
| 10 | above 18 kHz (+11.1 dB at 17.8 kHz) | above 18 kHz | 16127 Hz, 18.1 dB |
| Slope past the peak | −12.4 to −12.8 dB/oct | +6.0 to +6.3 dB/oct (marks 6–10) | −12.3 to −12.8 dB/oct |

At PEAK 7 the low-pass is a true 12 dB/oct filter in both types. The high-pass keeps its 6 dB/oct skirt below the peak.

The REV 1 LP fits leave 15 to 25° of phase unexplained (magnitude within 0.2 to 2 dB). Something adds lag beyond a 2-pole model, relative to the open take.

**REV 1 against REV 2**, at the same mark and PEAK 7: REV 2's peak sits 300 to 475 cents lower (marks 4 to 8), and is as high or higher (11.8 to 13.2 dB against 11.1 to 12.2 dB).

**The PEAK law at CUTOFF 6** (`peak_law.png`, `results.json` → `peak_law_cutoff6`). The peak is relative to the passband, at 0.3 V / 2 V p-p, with the fitted Q at 0.3 V:

| PEAK | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| LP, dB | 0.1 / 0.0 | 0.1 / 0.0 | 0.3 / 0.1 | 2.0 / 1.2 | 3.9 / 2.1 | 5.7 / 2.9 | 8.0 / 3.6 | 11.1 / 4.3 | 15.7 / 5.2 | oscillates | oscillates |
| LP Q | 0.26 | 0.50 | 0.62 | 0.82 | 1.09 | 1.40 | 1.92 | 3.00 | 7.08 | 1552 Hz, −7.2 dBFS | 1536 Hz, −5.2 dBFS |
| HP, dB | −0.1 | 0.0 | 2.3 / 0.9 | 5.0 / 1.9 | 7.3 / 2.4 | 9.2 / 2.8 | 11.2 / 3.1 | 13.1 / 3.4 | 14.9 / 3.8 | oscillates | oscillates |
| HP Q | 0.35 | 0.46 | 0.79 | 1.13 | 1.51 | 1.96 | 2.62 | 3.72 | 9.0 (weak tone 1293 Hz, −16.8 dBFS) | 1281 Hz, −9.6 dBFS | 1264 Hz, −8.0 dBFS |

- **The onset of oscillation.** 1/Q falls in a straight line with the mark: −0.208 a mark for LP (PEAK 3 to 8) and −0.151 for HP (3 to 7). It reaches zero at mark **8.57 (LP)** and **8.59 (HP)**. The data agree: the low-pass first oscillates by itself at PEAK 9 (`SW-LP06-pk9`), and the high-pass weakly at PEAK 8 (`SW-HP06-pk8`).
- **Frequency against PEAK.** As PEAK rises, the LP peak climbs towards the oscillation frequency (823 Hz at PEAK 2 to 1532 Hz at PEAK 8; oscillation at 1536 Hz). The HP peak comes down towards it (1554 Hz at PEAK 2, 1326 to 1345 Hz from PEAK 4; oscillation at 1264 Hz). That is a 2-pole resonance with a constant fc and a rising Q.

## 3. Large signal (2 V p-p) against small signal

`results.json` → `sweeps.takes.<take>."2V_over_0.3V_db"`, `peak_output_vs_selfosc`; `thd.png`.

**The resonant peak collapses at 2 V.** At PEAK 7 the peak above the passband falls as follows:

- **LP REV 1:** from 11.1–12.2 dB to 4.3–5.8 dB (6.4 to 7.0 dB less).
- **HP REV 1:** from 12.9–14.9 dB to 3.3–4.4 dB (9.2 to 10.5 dB less).
- **LP REV 2:** from 11.8–13.2 dB to 3.7–4.5 dB (8.1 to 8.7 dB less).

Two other things change with the level:

- **The fitted Q halves** (LP 6: 3.0 → 1.5; HP 6: 3.7 → 1.3; REV 2 LP 6: 3.3 → 1.6).
- **The peak moves away from fc.** The LP peak moves down about 100 cents and the HP peak up 100 to 275 cents. That is what a lower Q does to a 2-pole. A memoryless clip after the filter would not move the peak.

At PEAK 0 the change with level is small:

- The REV 1 LP corner rises 6 to 7 % (639 → 684 Hz at mark 6).
- The HP corner falls 12 to 23 %.
- The stopbands at 2 V stand 0.6 to 1.5 dB higher relative to the open take.

That stopband shift is about the open path's own 1.43 dB compression, which the attenuated stopband signal escapes. It is not a change in the filter.

**The resonance is clamped at the oscillation's level.** At 2 V p-p, the output at the HP's resonant peak equals that filter's own self-oscillation level within ±0.07 dB, at marks 2, 4, 6 and 8. For example, `SW-HP06-pk7` gives −7.99 dBFS against `SW-HP06-pk10`'s −8.01. The REV 1 LP's 2 V peak sits 1.8 to 2.3 dB under its oscillation level. At 0.3 V the peaks sit 10 dB (LP) and 5 dB (HP) under it.

So one amplitude limiter, the one that sets the oscillation's level, also limits the driven resonance. The 2026-11-06 report's choice between "saturation" and "a PEAK law" is answered by both:

- **The small-signal peak is set by the PEAK law:** about 11 dB (LP) and 13 dB (HP) at PEAK 7.
- **Above that, the limiter takes over.**

**REV 2 is different.** Its 2 V peak overshoots its oscillation level by 3.2 to 3.9 dB, so its peak is not held at the oscillation's amplitude. It still compresses by 8 to 9 dB.

**Harmonics** (`thd.png`; `results.json` → `levels.<lv>.harmonics`, only where 6 dB above that harmonic's noise):

- **Open path, 0.3 V.** REV 1 already makes k2 at −40 dB, flat from 63 Hz to 2 kHz. REV 2 makes −53 dB. The second harmonic at small signal belongs to the REV 1 filter or its path.
- **Open path, 2 V.** k2 and k3 are about equal: −27/−26 dB (REV 1) and −29/−29 dB (REV 2).
- **At PEAK 7 near the peak**, the distortion rises:
  - LP 6, 2 V: −17 dB at 500 Hz to 1 kHz (k2 −21.8, k3 −18.9 at 500 Hz).
  - HP 6, 2 V: −16 dB at 1 kHz (k3 −18.1).
  - At 0.3 V: −30 dB (LP 6, k2) and −24 dB (HP 6) at 1 kHz.
  - REV 2 LP 6 is mostly k3: −23.2 dB at 1 kHz at 2 V, and −43 to −50 dB at 0.3 V.

## 4. The high-pass top end above 8 kHz

`results.json` → `levels.<lv>.hp_top`, mean dB relative to the open take:

| Take | 2.5–5 kHz | 5–8 kHz | 8–12 kHz | 12–16 kHz | 16–18 kHz | 8–12 kHz at 2 V |
|---|---|---|---|---|---|---|
| SW-HP04-pk0 | −0.15 | −0.05 | −0.03 | −0.01 | −0.02 | −0.02 |
| SW-HP06-pk0 | −1.92 | −0.75 | −0.35 | −0.18 | −0.13 | −0.27 |
| SW-HP08-pk0 | −8.86 | −6.20 | −4.44 | −3.15 | −2.46 | −3.79 |
| SW-HP10-pk0 | −16.8 | −12.4 | −9.75 | −7.97 | −7.04 | −8.81 |

**There is no separate top loss.** In every HP take the response rises monotonically to 18 kHz. It never turns down. The fitted first-order-skirt model explains SW-HP08-pk0 from 1.8 to 17.8 kHz within 0.03 dB rms.

What 2026-11-06 saw as "a loss above 8 kHz from mark 7" is this filter's slow approach to its passband. The −3 dB point lies an octave above the oscillation frequency (14.3 kHz at mark 8), and the skirt is first order. 2026-11-06 reported −8.1 dB at HP 7. Between marks 6 (−0.35 dB) and 8 (−4.4 dB) this session would put HP 7 at roughly −1.5 to −2.5 dB. That old figure is not reproduced. Its 22 s open take, the one 2026-11-06 itself flagged, may be part of the reason.

**The top end barely depends on the level.** 2 V shows 0.6 to 0.9 dB less loss. That is the open path's compression again, as at PEAK 0, not a level-dependent loss.

**The PEAK 7 HP takes keep their peak at mark 8** (12.9 dB at 7.7 kHz in `SW-HP08-pk7`). On 2026-11-06 the HP 8 PEAK 7 peak was 10.2 dB.

## 5. Cross-checks

**Sweep peaks against self-oscillation.** At PEAK 7 the peak lies within ±160 cents of the same mark's oscillation:

- LP: +118, +12, −79, −156 cents at marks 2, 4, 6, 8.
- HP: +63, +148, +108, −105 cents.
- REV 2: −23, +75, +15, +75, +34, +78 cents at marks 0 to 10.

Part of this is the 2-pole offset (a peak sits below fc for LP and above it for HP). Part is setting the knob by hand: a tenth of a mark is about 150 cents. The PEAK 0 corners sit at fixed ratios to the oscillation (section 2).

**Against 2026-11-06** (`cross_checks`):

| | 2026-11-06 | 2026-11-23 | Difference |
|---|---|---|---|
| LP 6 PEAK 7 peak | 1519 Hz, 12.2 dB | 1467 Hz, 11.1 dB | 60 cents |
| LP 8 PEAK 7 peak | 8316 Hz, 11.8 dB | 7948 Hz, 12.2 dB | 78 cents |
| HP 6 PEAK 7 peak | 1305 Hz, 18.8 dB | 1345 Hz, 13.1 dB | −53 cents |
| HP 8 PEAK 7 peak | 7768 Hz, 10.2 dB | 7722 Hz, 12.9 dB | 10 cents |
| REV 2 LP 6 / 8 / 10 PEAK 7 | 1194 / 6183 / 15957 Hz | 1199 / 6041 / 16127 Hz | −6 / +40 / −18 cents |
| LP 4 / 6 / 8 PEAK 0, −10 dB | 366 / 1822 / 14342 Hz | 381 / 1773 / 13923 Hz | −70 / +47 / +51 cents |
| LP 6 / 8 PEAK 0, −3 dB | 642 / 4022 Hz | 639 / 3739 Hz | |
| HP 6 / 10 PEAK 0, −10 dB | 497 / 9325 Hz | 471 / 9352 Hz | +91 / −5 cents |
| REV 2 LP 4 / 6 PEAK 0, −10 dB | 393 / 1735 Hz | 409 / 1834 Hz | −66 / −96 cents |

The other dial-law comparisons:

| | Cents a mark, 5→8 |
|---|---|
| REV 1 self-oscillation, this session | LP 1450, HP 1510 |
| 2026-11-06, PEAK 7 peaks | LP 1447, HP 1507 |
| D87 build, PEAK 7 | LP 1439, HP 1446 |

- **The 2026-11-06 PEAK 7 peaks at marks 5 to 8 against this session's self-oscillation:** LP −48, −19, +59, −77 cents, and HP −67, +55, +93, −94 cents.
- **The two sessions agree within about a tenth of a mark everywhere.** The exception is the 2026-11-06 REV 2 LP 8 PEAK 0 take: its −10 dB point at 5632 Hz against 12.3 kHz now, and its 2-pole fit was 3.4 dB rms off then. That take looks misset.
- **The HP 6 PEAK 7 height differs: 18.8 dB then, 13.1 dB now.** 2026-11-06 measured it on the harmonics of a saw, interpolated between them.

**The drive of 2026-11-06 in this session's terms** (`saw_drive_equivalent`, from `CHK-open-r2`, the same panel and program). Through the open path, VCO 1's saw at LEVEL 5 equals these voltages at EXT SIGNAL IN:

- the fundamental: 0.18 V p-p;
- the 6th harmonic, near LP 6's peak: 0.030 V p-p;
- the 32nd harmonic: 0.004 V p-p.

This assumes the VCO and EXT SIGNAL IN reach the filters at the same point. On that assumption, 2026-11-06's drive was comparable to this session's 0.3 V sweep. The LP PEAK 7 heights agree accordingly: 12.2 and 11.8 dB then, 11.1 and 12.2 dB now.

**The −40 dB floor with the low-pass shut** (2026-11-06, "Still differs") **does not appear with the external input.** `SW-LP00-pk0` and `SW-LP02-pk0` at 2 V are measured down to −52 dB relative to the open take, and are then limited by noise above 330 Hz. REV 2 LP 0 and 2 go down to −63 dB. So the floor seen on 2026-11-06, with the VCO driving, was not the filter passing its own input. It is more likely VCO signal reaching the output around the filter. This session has no take with the low-pass shut and a VCO playing, so that can't be tested here.

## What it implies for the emulation

1. **D87 holds where it was fitted, marks 5 to 8.** The self-oscillation, measured with nothing to interpolate, gives 1450 (LP) and 1510 (HP) cents a mark between marks 5 and 8. 2026-11-06 gave 1447 and 1507. The D87 build's ngspice oscillation lies within −15 and +17 cents at LP 6 and 8, and within +80 and −121 cents at HP 6 and 8.
2. **D87 does not hold below mark 5.** The D87 build oscillates 252 cents flat at LP 4, and 305 and 292 cents flat at HP 2 and 4. LP 2 is within 20 cents. The K-2's dial is not one straight exponential (section 1). A 430k summing resistor with a linear pot can't follow the bend. For the owner:
   - refit D87's trim and resistor over marks 2 to 8 using the self-oscillation table; or
   - keep D87 and add a measured per-mark correction of the cutoff control (a pot-law table).

   Since D97 established that the marks are exact, either correction is electrical. The bottom of the dial is a floor near 20 Hz (REV 1) and 32 Hz (REV 2) at marks 0 and 1; the model should reproduce that too.
3. **The high-pass's first-order skirt** (≤ 6 dB/oct, −3 dB an octave above the oscillation) is what 2026-11-06 called the top loss. The test is an AC sweep of the D87 build (`filter_ac --reference`) at HP 6 and 8, PEAK 0, against `SW-HP06-pk0` and `SW-HP08-pk0`. If the circuit's skirt is steeper or its corner closer to the oscillation, that is the remaining difference, and it is not a separate loss. The same comparison for the LP: Q 0.26 to 0.34 and −3 dB at 0.42 times the oscillation frequency at PEAK 0.
4. **Resonance: the PEAK law is the bigger factor, and the limiter sets the ceiling.**
   - The K-2's small-signal PEAK 7 peak is 11 dB (LP 6) and 13 dB (HP 6). The drawn circuit's small-signal peak was 21.0 dB (LP 7) and 20.4 dB (HP 6) on 2026-11-07.
   - The K-2 oscillates by itself from about PEAK 8.6, against the drawn circuit's 7 to 8. That is about one PEAK mark later.
   - The circuit's drawn drive reproduced 2026-11-06's heights through saturation. These sweeps show the same heights at a near-small-signal 0.3 V, where the peak output is 5 to 10 dB below the clamp. That favours a PEAK law (less loop gain per mark) over the drive.
   - The 1/Q-against-mark line (−0.208 and −0.151 a mark, zero at 8.6) is a direct target for VR19/PEAK's law. The 2 V clamp at the oscillation level is a target for the D9/D10 (HP) and D20/D21 (LP) limiters.
5. **REV 2 (D95–D97).**
   - The REV 2 low-pass's dial is 1420 cents a mark between 6 and 8, the same as on 2026-11-06, so D97's 240K low-pass sum still fits there.
   - It is flatter below mark 6 (1317 cents a mark fitted over 2–8) and bends over at 9 and 10. D97 was fitted only at marks 6 and 8.
   - REV 2's resonance compresses by 8 to 9 dB at 2 V p-p. The KLM-307 bench predicted that its height hardly depends on the drive. So either the K-2's REV 2 is not driven the way the bench assumes, or the input reaches the filter hotter. VR2 (0.4, provisional) can be refit to PEAK 7 at the two levels.
   - This session has no REV 2 PEAK-law takes and no REV 2 high-pass takes. VR1 and the REV 2 PEAK law can't be refit from it.
6. **The 2 V level is a large signal for the whole path.** With the filters open, it compresses 1.4 dB (REV 1) and distorts at −23.5 dB. The REV 1 open path already has −40 dB of second harmonic at 0.3 V. The emulation's input-to-filter path and its operating point need this, apart from the filters.

## Anything that looks wrong

- **The B2 copy reads 1.0057 times the nominal drive in all 54 takes** (spread 0.00004). The meter gives ES-3 out 3 a gain of 1.0144. B2 was calibrated in CAL-3 from out 1 (gain 1.0069), but in the takes it carries out 3. The 0.86 % gap is unexplained. It could be output loading, which the open-circuit meter readings don't include; the EG2 loading check found 0.7 % for a K-2 output. It shifts every absolute EXT-IN volt figure by under 0.1 dB and cancels in every response ratio.
- **The self-oscillation at CUTOFF 9 (REV 1) is ambiguous**: 23.0 kHz, or 25.0 kHz aliased. At CUTOFF 10 nothing is in band.
- **REV 1 LP PEAK 7 fits leave 15 to 25° of phase** unexplained (section 2).
- **The latency moved by two samples across the block** (12396.88 once). Aligning on each take's own B2 handles it.

## How to reproduce

```
cd session-2026-11-23/analysis/filter
/tmp/ms20ui/venv/bin/python analyse.py     # about 30 s: reads takes/, es6-cal.json, es3-meter.json, manifest.jsonl
/usr/bin/python3 plots.py                  # the PNGs (the session venv has no matplotlib)
```

The scripts:

- **`common.py`**: manifest rule, calibration and the drive. Its sweep copy matches `rec23.es3_signal('sweeps')` to 0.0 (`common.check_against_rec23()`).
- **`ess.py`**: the deconvolution.
- **`selfosc.py`**: self-oscillation.
- **`sweeps.py`**: responses, corners, fits and harmonics.
- **`analyse.py`**: comparisons and `results.json`.

None of them opens an audio or MIDI device.
