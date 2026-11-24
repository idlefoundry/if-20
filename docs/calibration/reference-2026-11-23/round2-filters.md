# The filters, round 2 of the session of 2026-11-23

What the K-2 MK II's filters measured in round 2 (take-list rows 212–294, blocks `r2-rev2` and `r2-mod`). Round 2 fills the gaps round 1 left: the REV 2 high-pass (its self-oscillation, its responses and its PEAK law), the REV 2 low-pass PEAK law, and the filters' EG2 and MG depth laws. Every number below comes from `results.json`, which `analyse.py` writes from the takes. Take names are given so each figure can be traced. Round 1's figures are quoted from `../filter/results.json`. The machine-readable per-mark values for the calibration fit are in `results.json` → `laws`.

## What was measured, and how

**Takes used.** All 83 round-2 takes recorded cleanly, and none is void. The file for each stage follows round 1's rule (`common.valid_files()`).

- **REV 2 high-pass self-oscillation.** Ten takes, `R2-SELF-HP00` to `-HP10` without mark 6. Each is at HP PEAK 10, VCO 1 LEVEL 0, with MIDI 60 held from 1 s to 4 s. Mark 6 comes from the quiet stretch between the two sweeps of `R2-SW-HP06-pk10` (gate held, no drive), as round 1 did for its REV 1 mark 6.
- **REV 2 high-pass sweeps.** Twelve takes, `R2-SW-HPmm-pk0` and `-pk7` at marks 0, 2, 4, 6, 8 and 10.
- **REV 2 PEAK law at CUTOFF 6.** Twenty-two takes, `R2-SW-HP06-pk0` to `-pk10` and `R2-SW-LP06-pk0` to `-pk10`. The LP pk0 and pk7 takes are round 1's own; the rest are round 2's.
- **Depth laws.** Ten takes, `MOD-LP-02` to `-10` and `MOD-HP-10` to `-02`. These are REV 1, CUTOFF 2 and PEAK 10, with both depth knobs (EG2 and MG) at the same mark. VCO 1 LEVEL is 0, MG FREQ 1, and EG1 and EG2 have ATTACK and RELEASE 5. MIDI 60 is held from 1 s to 9 s in an 18 s take. `MOD-LP-02` failed the clipping check only on ES-6 A5 (KBD CV), which this analysis does not use.

**Method.** Round 1's code is imported unchanged, not copied: `ess.py`, `sweeps.py` and `selfosc.py`. The new scripts are `selfosc_r2.py`, `sweeps_r2.py`, `track.py` and `mod.py`.

- **Sweeps.** As round 1: each sweep is deconvolved against rec23's drive and aligned on the take's own B2 copy. The response R(f) is the take's transfer function divided by the REV 2 open take's at the same drive level. That open take is round 1's `R2-SW-LP10-pk0`.
  - Round 2's `R2-SW-HP00-pk0` is the same panel 3.5 hours later. Between 30 Hz and 16 kHz it agrees with the open take within 0.089 dB at most and 0.017 dB rms (0.3 V), and within 0.026 dB and 0.007 dB rms (2 V). So round-1 and round-2 sweeps share one reference.
  - Corners, slopes, peaks, harmonics and the 10 dB noise rule are round 1's.
  - For the high-pass, two models are added beside round 1's (2 poles, zeros at DC and a free fz): a 1-pole high-pass, and the textbook 2-pole high-pass with a double zero at DC. A steepest-octave slope is also computed on the skirt, by least squares over any one-octave stretch.
- **Self-oscillation.** This is round 1's `selfosc.measure` on main over 1.5–3.8 s. Main is not voltage-calibrated, but it uses the same scale (trim +20 dB) in every take of both rounds.
- **Depth laws.** The self-oscillation is tracked cycle by cycle (`track.py`). The main audio is band-limited to 5 Hz–6 kHz and run through a Schmitt trigger at ±35 % of the running peak. Each period is measured between interpolated zero crossings. `mod.py` then fits log2 f = a + b·EG2(t − τ) + c·MG(t − τ):
  - **The fit compares like with like.** Each cycle's 1/T is set against the model's mean frequency over that same cycle. That is exact whatever the sweep rate, so a 4-octave MG swing within a few cycles biases nothing.
  - **EG2** is ES-6 A2 in calibrated volts times 1.0074, which removes the ES-6's measured loading. **MG** is ES-6 A6 (MG triangle OUT) as read, since its loading was not measured. In these takes the MG runs from −2.67 to +2.55 V at 0.961 Hz.
  - **τ** is scanned from −30 to +60 ms in 0.5 ms steps.
  - **Selection.** A cycle is used if it is clean (its period within 25 % of both neighbours) and its level is within 30 dB of the sustained level. It must also lie, by the model, between 25 Hz and 18 kHz. The band test uses the fitted model rather than the measured pitch, so cutting out-of-band cycles cannot bias the fit, and the fit is iterated until the selection settles. Cycles more than max(100 cents, 6 × the median absolute residual) off are dropped as tracking slips: one each in `MOD-HP-08` and `MOD-HP-10`, none elsewhere.
- **Time base.** Main and the ES-6 returns share a time base to 0.019 ms. That is the open path's group delay, main against B2, over 300 Hz–3 kHz in both REV 2 open takes. So τ needs no converter correction.

**Figures:** `dial_law_r2.png`, `responses_r2hp.png`, `peak_law_r2.png`, `compression_r2.png`, `mod_tracks.png` and `mod_laws.png`.

## 1. The REV 2 high-pass CUTOFF dial, from self-oscillation

`results.json` → `selfosc.table_by_mark`, `selfosc.dial_law_rev2_hp`; `dial_law_r2.png`. Each cell gives the frequency in Hz and the fundamental's level in dBFS rms. The three right-hand columns are round 1's.

| CUTOFF | HP REV 2 (round 2) | LP REV 1 | HP REV 1 | LP REV 2 |
|---|---|---|---|---|
| 0 | 33.17, −13.4 | 19.45, −5.2 | 19.87, −8.2 | 32.43, −12.6 |
| 1 | 38.01, −12.6 | 22.37, −5.1 | 25.59, −8.0 | 35.06, −12.3 |
| 2 | 59.36, −11.3 | 53.16, −5.1 | 57.36, −7.9 | 59.47, −11.1 |
| 3 | 115.7, −10.5 | 132.4, −5.1 | 134.0, −7.9 | 119.9, −10.4 |
| 4 | 236.6, −10.1 | 319.9, −5.1 | 287.3, −7.9 | 268.6, −10.1 |
| 5 | 482.1, −10.0 | 705.3, −5.2 | 598.7, −8.0 | 560.8, −10.0 |
| 6 | 954.6, −9.9 (`R2-SW-HP06-pk10` gap) | 1535.9, −5.2 | 1264.3, −8.0 | 1147.8, −10.0 |
| 7 | 2201.6, −10.0 | 3510.9, −5.3 | 3046.9, −8.3 | 2465.1, −9.9 |
| 8 | 5352.8, −10.7 | 8696.0, −5.5 | 8202.4, −10.0 | 5922.9, −10.0 |
| 9 | 11513.1, −13.2 | 22995 (*) | 23050 (*) | 11512.6, −10.2 |
| 10 | 14863.1, −14.9 | nothing in band | nothing in band | 15417.8, −10.3 |

(*) The tone lies above the 828ES's 21.8 kHz passband edge, so it is ambiguous with 48 kHz − f (round 1).

**Every REV 2 high-pass mark oscillates, and every one is in band.** The highest tone is 14.86 kHz at mark 10, well under 21.8 kHz, so no mark is ambiguous. The pitch is steady: its spread is 0.04 to 0.62 cent over 0.25 s pieces at every mark.

**The level is flat once the path's own roll-off is put back.** The raw level falls from −9.9 dBFS at mid marks to −13.4 at mark 0 and −14.9 at mark 10. That fall follows the REV 2 open path's response at the tone's frequency (−3.0 dB at 33 Hz, −3.5 dB at 11.5 kHz, −5.4 dB at 14.9 kHz). With that response removed, every mark lies between −10.4 and −9.5 dBFS.

That rests on one assumption, so it is judgement, not measurement: that the self-oscillation passes through the same roll-off as the EXT SIGNAL IN path. These takes can't place the roll-off before or after the filter.

**Shape.** The REV 2 HP oscillation is nearly symmetric: k3 is −27.0 dB and k2 is −31.2 dB at marks 5 and 6, for a THD of −25.6 dB. It is a little more distorted than REV 2 LP's (THD −28.2, k2 −54 dB) and far cleaner than REV 1's (THD −16.4).

**The dial's law**, in cents per mark between neighbouring marks:

| | 0–1 | 1–2 | 2–3 | 3–4 | 4–5 | 5–6 | 6–7 | 7–8 | 8–9 | 9–10 | 5→8 | 2→8 fit |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| HP REV 2 | 235 | 772 | 1156 | 1238 | 1232 | 1183 | 1447 | 1538 | 1326 | 442 | **1389** | 1286 |
| LP REV 2 (round 1) | 135 | 915 | 1215 | 1396 | 1275 | 1240 | 1323 | 1518 | 1151 | 506 | 1360 | 1317 |
| HP REV 1 (round 1) | 438 | 1397 | 1468 | 1321 | 1271 | 1294 | 1523 | 1714 | | | 1510 | 1399 |

- **REV 2 HP has the REV 2 LP's shape.** It floors near 33 Hz at marks 0 and 1, rises at 1150 to 1240 cents a mark from 2 to 6, steepens to 1450–1540 from 6 to 8, and bends over at 9 and 10.
- **REV 2 HP against REV 2 LP** (HP minus LP, round 1's LP), in cents: +39, +140, −3, −62, −219, −262, −319, −196, −175, +0.07 and −63 at marks 0 to 10. The two are equal at marks 2 and 9 and the HP lies 60 to 320 cents lower in between.
- **REV 2 HP against REV 1 HP**, in cents: +888, +685, +59, −253, −336, −375, −486, −563 and −739 at marks 0 to 8. That is the same pattern round 1 found for REV 2 against REV 1 in the low-pass: higher at the bottom, lower and lower from mark 3 up.
- **Mark 6 sits low on the 2→8 line**: −196 cents. It is the only mark taken from a sweep take, whose knob was set separately. Its PEAK 0 corner (`R2-SW-HP06-pk0`, section 2) agrees with it within 108 cents, so a misset knob of about a tenth of a mark is the likely reason (judgement).
- **The mark 9 coincidence.** REV 2 HP mark 9 (`R2-SELF-HP09`, 11513.10 Hz) and round 1's REV 2 LP mark 9 (`R2-SELF-LP09`, 11512.63 Hz) agree within 0.07 cent. With knobs set by hand, where a tenth of a mark is about 130 cents, that is unlikely to be chance. It could mean both filters reach a common limit near mark 9, but mark 10 differs again (14863 against 15418 Hz). This data can't explain it.

**REV 2 LP mark 6 again in round 2.** The quiet stretch of `R2-SW-LP06-pk10` gives 1181.1 Hz at −9.95 dBFS. That is 49.5 cents above round 1's `R2-SELF-LP06` (1147.8 Hz), from setting the knob again.

## 2. The REV 2 high-pass responses

`results.json` → `rev2_hp_responses`; `responses_r2hp.png`.

**PEAK 0: REV 2's high-pass is a first-order high-pass with its corner at the self-oscillation frequency.**

| Mark | −3 dB (passband), 0.3 V / 2 V | −10 dB re open | Skirt slope (f3/8–f3/2) | 1-pole fit fc (rms) | f3 vs self-osc | REV 1 HP −3 dB | REV 2 LP −3 dB |
|---|---|---|---|---|---|---|---|
| 0 | below 25 Hz | below 25 Hz | | | | below 25 Hz | below 25 Hz |
| 2 | 40 / 38 Hz | below 25 Hz | | 15 Hz (0.96 dB, 5.7°) | −675 cents | 85 Hz | 34 Hz |
| 4 | 235 / 212 Hz | 72 Hz | +4.0 dB/oct | 152 Hz (0.95 dB, 15.6°) | −8 | 562 Hz | 175 Hz |
| 6 | 1016 / 885 Hz | 335 Hz | +5.5 | 948 Hz (0.21 dB, 4.7°) | +108 | 2437 Hz | 800 Hz |
| 8 | 6110 / 5394 Hz | 2043 Hz | +5.6 | 6057 Hz (0.04 dB, 0.9°) | +229 | 14.3 kHz | 4529 Hz |
| 10 | 16326 / 14806 Hz | 5450 Hz | +5.6 | 16267 Hz (0.02 dB, 0.3°) | +163 | above 18 kHz | above 18 kHz |

- **Marks 6 to 10.** The skirt never exceeds 6.6 dB/oct over any octave. A single pole fits within 0.02 to 0.21 dB rms, and its corner lies within +108 to +229 cents of the same mark's self-oscillation.
- **Marks 2 and 4 are shallower.** The skirt is 4.0 dB/oct at mark 4 and the 1-pole fit leaves about 1 dB. Their stopband reaches the 25 Hz edge of the usable band, so the low-frequency shape there is not well enough measured to model (judgement).
- **The textbook 2-pole high-pass does not fit at PEAK 0.** Its Q runs to the fit's 0.05 floor. Round 1's free-zero model degenerates the same way: one pole far below the band, nearly cancelled by its zero.
- **Against REV 1 HP.** REV 1's high-pass also has a first-order skirt (+3.1 to +3.6 dB/oct), but its −3 dB point lies about an octave above its oscillation (round 1). REV 2's sits at its oscillation, so at the same mark its corner is 1.1 to 1.6 octaves lower (mark 6: 1016 Hz against 2437 Hz).
- **Against REV 2 LP.** REV 2's low-pass at PEAK 0 is close to second order (−9.7 to −10.4 dB/oct, Q 0.36 to 0.50). The REV 2 high-pass is not.
- **At 2 V** the corners lie 9 to 13 % lower at marks 4 to 10 (mark 6: 885 Hz). That is the open path's own −0.81 dB compression, which the attenuated stopband escapes. Relative to the open take, the stopband stands 0.4 to 0.9 dB higher at 2 V, while its absolute gain is unchanged within about 0.2 dB. Round 1 found the same for REV 1.
- **No top loss.** The REV 2 HP at PEAK 0 rises monotonically to its passband. Its mean level 8–12 kHz is −0.01 dB at mark 6 and −1.43 dB at mark 8 (`hp_top`).

**PEAK 7.** The peak is relative to the passband, at 0.3 V and then 2 V p-p:

| Mark | Peak, 0.3 V | Height 0.3 / 2 V | Peak vs self-osc | Fit Q, fz/fc (rms) | Skirt below peak | THD at the peak, 0.3 / 2 V |
|---|---|---|---|---|---|---|
| 0 | 33.4 Hz | 14.6 / 6.8 dB | +12 cents | 2.1, 2.7 (0.82 dB) | | — / — |
| 2 | 62.1 Hz | 14.4 / 4.4 dB | +78 | 2.1, 2.2 (1.0 dB) | | −33.5 / −15.3 dB |
| 4 | 241.3 Hz | 14.1 / 3.2 dB | +34 | 3.3, 1.44 (0.80 dB) | +4.0 dB/oct | −31.3 / −12.6 dB |
| 6 | 1037.5 Hz | 14.6 / 3.1 dB | +144 | 4.5, 1.07 (0.38 dB) | +5.9 | −30.9 / −12.8 dB |
| 8 | 5701.8 Hz | 14.8 / 3.8 dB | +109 | 4.9, 1.02 (0.37 dB) | +6.3 | −33.6 / −15.2 dB |
| 10 | 15443 Hz | 14.9 / 4.1 dB | +66 | 4.9, 0.99 (0.26 dB) | +6.4 | — / — |

- **The peak height is the same at every mark.** It is 14.1 to 14.9 dB at 0.3 V. Round 1's REV 1 HP gave 12.9 to 14.9 dB, and REV 2 LP 9.7 to 13.2 dB (18.1 at mark 10).
- **The skirt below the peak stays first order**: +5.9 to +6.4 dB/oct at marks 6 to 10, as in REV 1 (+6.0 to +6.3). The steepest octave, just under the peak, is 7.9 to 8.8 dB/oct.
- **The fitted zero converges on the pole.** fz/fc falls from 2.7 at mark 0 to 1.0 at mark 10. The textbook double-zero 2-pole leaves 3.2 to 4.7 dB rms and does not describe it.
- **The peak lies 12 to 144 cents above the same mark's oscillation.** That is a high-pass 2-pole's offset plus knob setting, as in round 1.
- **At 2 V the peak collapses to 3.1–4.1 dB** (marks 4–10), and the distortion at the peak rises from about −31 dB to −13 to −15 dB, mostly k2. For example, `R2-SW-HP06-pk7` at 2 V has k2 −14.3 and k3 −18.4 dB. Section 3 quantifies this.

## 3. The REV 2 PEAK law at CUTOFF 6

`results.json` → `peak_law_cutoff6`, `laws.REV2_HP_PEAK_at_CUTOFF6_*` and `laws.REV2_LP_PEAK_at_CUTOFF6_*`; `peak_law_r2.png`, `compression_r2.png`. The peak is relative to the passband, at 0.3 V / 2 V p-p.

| PEAK | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| HP, dB | 0.0 / 0.1 | 0.1 / 0.2 | 1.1 / 1.0 | 3.1 / 2.2 | 5.3 / 2.8 | 8.2 / 2.7 | 11.1 / 2.9 | 14.6 / 3.1 | 15.5 / 3.3 | 18.4 / 3.4 | 18.4 / 3.4 |
| HP Q (fit) | — | 0.55 | 0.68 | 0.90 | 1.19 | 1.69 | 2.58 | 4.51 | oscillates: 997 Hz, −14.1 dBFS | 967 Hz, −10.6 dBFS | 955 Hz, −9.9 dBFS |
| HP Q from height | — | — | 0.98 | 1.32 | 1.77 | 2.52 | 3.55 | 5.36 | | | |
| HP peak, Hz | | | 1489 | 1216 | 1115 | 1053 | 1023 | 1038 | | | |
| LP, dB | 0.1 / 0.0 | 0.1 / 0.0 | 0.1 / 0.0 | 0.9 / 0.8 | 2.7 / 1.9 | 5.0 / 2.8 | 7.8 / 3.3 | 12.1 / 3.7 | 15.1 / 4.2 | 16.8 / 4.6 | 18.2 / 5.5 |
| LP Q (fit) | 0.36 | 0.54 | 0.73 | 0.73 | 0.94 | 1.27 | 1.83 | 3.25 | 6.77 | oscillates: 1195 Hz, −10.8 dBFS | 1181 Hz, −10.0 dBFS |
| LP Q from height | — | — | — | 0.95 | 1.25 | 1.69 | 2.40 | 3.98 | 5.64 | | |
| LP peak, Hz | | | | 812 | 1023 | 1131 | 1182 | 1199 | 1199 | | |

"Q from height" is the Q of a 2-pole whose peak stands that high above its passband. It needs no phase and no model of the high-pass's zero. It is left out under 0.5 dB, where a peak can't be told from ripple.

**The onset of self-oscillation.** The table below fits 1/Q against the mark at 0.3 V, over the marks where the filter does not oscillate by itself:

| | 1/Q per mark | 1/Q = 0 at | Last three marks only | From "Q from height" | First mark oscillating alone |
|---|---|---|---|---|---|
| HP REV 2 (3–7) | −0.224 | **7.82** | 8.17 (5–7) | 8.06 | **8** (weakly: −14.1 dBFS against −9.9 at PEAK 10) |
| LP REV 2 (3–8) | −0.245 | **8.36** | 8.68 (6–8) | 8.59 | **9** |
| HP REV 1, round 1 (3–7) | −0.151 | 8.59 | | | 8 (weakly, −16.8 dBFS) |
| LP REV 1, round 1 (3–8) | −0.208 | 8.57 | | | 9 |

- **REV 2's 1/Q is not a straight line.** It falls by 0.37, 0.35, 0.28, 0.25, 0.20 and 0.17 a mark from PEAK 1 to 7 (HP), flattening as it nears zero. So the straight line over 3–7 reaches zero early, and the last three marks put the onset later. Both bracket the observation.
- **HP REV 2 oscillates alone from PEAK 8** (`R2-SW-HP06-pk8`, 997 Hz), between the two extrapolations (7.8 to 8.2). Its 1/Q zero lies about half a mark below REV 1 HP's 8.59. REV 1 HP also oscillated weakly at PEAK 8 in round 1, but at −16.8 dBFS against REV 2's −14.1.
- **LP REV 2 oscillates alone from PEAK 9** (`R2-SW-LP06-pk9`, 1195 Hz) and not at 8. Its zero lies at 8.4 to 8.7, the same as REV 1 LP's 8.57.
- **REV 2's 1/Q falls faster per mark than REV 1's**: −0.224 against −0.151 (HP), and −0.245 against −0.208 (LP). It starts higher at low PEAK: Q 0.55 against REV 1's 0.46 at HP PEAK 1. At PEAK 7 REV 2 HP has more resonance than REV 1 HP (14.6 against 13.1 dB, Q 4.5 against 3.7). REV 2 LP has about the same as REV 1 LP (12.1 against 11.1 dB, Q 3.2 against 3.0).
- **Peak frequency against PEAK.** As in REV 1, the HP peak comes down towards the oscillation as PEAK rises: from 1489 Hz at PEAK 2 to 1023–1038 Hz at 6–7, against oscillation at 955 Hz. The LP peak climbs towards it: from 812 Hz at PEAK 3 to 1199 Hz, against oscillation at 1181 Hz. That is a 2-pole with a fixed fc and a rising Q.
- **The fits.** The REV 2 LP fits leave 15 to 21° of phase at PEAK 4 to 8 (magnitude 0.6 to 0.8 dB rms), as round 1's REV 1 LP fits did. The two Q columns therefore differ by up to 0.9 at PEAK 7, which is the model's uncertainty. Where the filter oscillates alone (HP 8–10, LP 9–10), the sweep is not a linear response and its Q is not a measurement.

**Saturation and compression at 2 V p-p.** The open path itself compresses by 0.81 dB at 2 V (round 1, REV 2). The compression below is 2 V over 0.3 V in the same take, at the 0.3 V peak frequency, less that 0.81 dB:

| PEAK | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 (osc.) | 10 (osc.) |
|---|---|---|---|---|---|---|---|---|---|
| HP compression, dB | −0.1 | −0.9 | −2.5 | −5.0 | −8.1 | **−11.0** | −11.9 | −13.9 | −14.5 |
| HP output at the peak, 2 V, dBFS | −8.9 | −7.7 | −7.1 | −6.7 | −6.4 | −6.2 | −6.1 | −5.9 | −5.9 |
| HP THD at the peak, 0.3 / 2 V, dB | −54 / −27 | −51 / −20 | −47 / −16 | −43 / −14 | −38 / −13 | −31 / −13 | −27 / −12 | | |
| LP compression, dB | −0.05 | −0.2 | −0.8 | −2.4 | −4.8 | **−8.7** | −11.2 | −11.4 | −11.7 |
| LP output at the peak, 2 V, dBFS | −10.7 | −9.1 | −7.9 | −7.1 | −6.6 | −6.1 | −5.7 | −5.3 | −4.3 |
| LP THD at the peak, 0.3 / 2 V, dB | | — / −30 | −59 / −29 | −57 / −27 | −52 / −25 | −43 / −23 | −33 / −26 | | |

- **REV 2 compresses as much as REV 1, or more.** This contradicts the KLM-307 bench prediction that REV 2's resonance height hardly depends on the drive. At PEAK 7, going from 0.3 V to 2 V, the peak height falls from 12.1 to 3.7 dB (LP, 8.3 dB less) and from 14.6 to 3.1 dB (HP, 11.5 dB less). With the same measure, round 1's REV 1 takes compress by 6.9 dB (`SW-LP06-pk7`) and 9.7 dB (`SW-HP06-pk7`). So REV 2 compresses 1.3 to 1.8 dB more than REV 1 at PEAK 7.
- **The compression is a ceiling on the output, not a fixed loss.** From PEAK 5 to 10 the HP's 2 V output at the peak rises only 0.8 dB (−6.7 to −5.9 dBFS), while its 0.3 V output there rises 10.2 dB. The compression starts once the peak output, scaled from 0.3 V, would pass about −8 dBFS: from PEAK 3 (HP) and PEAK 4 (LP).
- **Where the ceiling sits.** In both REV 2 filters it lies 3.7 to 3.9 dB above the filter's own oscillation level at PEAK 7. The 2 V peak output is −6.2 (HP) and −6.1 dBFS (LP), against −9.9 dBFS oscillation. It rises slowly with PEAK: +2.2 dB at HP PEAK 3, +4.1 dB at PEAK 10. Round 1's REV 2 LP takes gave the same +3.2 to +3.9 dB. REV 1 is different: round 1 found the REV 1 HP's 2 V peak held at its oscillation level within ±0.07 dB, and the REV 1 LP's 1.8 to 2.3 dB under it.
- **So REV 2 is limited too, but its driven ceiling is about 4 dB above the amplitude it oscillates at.** The limiter that sets REV 2's oscillation level is therefore not the same simple clamp that limits the driven resonance (judgement). REV 1's single limiter does both.
- **The two REV 2 filters distort differently.** The high-pass's distortion is mostly even: k2 −14.3 and k3 −18.4 dB at the PEAK 7 peak at 2 V. The low-pass's is odd (k3 −23.5, k2 −55 dB), as round 1 found at PEAK 7.
- **The peak moves with the drive.** At 2 V both REV 2 peaks move down: by 75 to 225 cents in the HP and 100 to 250 cents in the LP (PEAK 3 to 8). The fitted Q roughly halves (HP PEAK 7: 4.5 → 1.5; LP: 3.2 → 1.6). The fitted fc also falls, by 17 % in the HP (1042 → 877 Hz at PEAK 7) and 2 % in the LP (1260 → 1237 Hz). REV 1's HP peak moved up instead (round 1), as a lower Q alone predicts. A memoryless clip after the filter would not move the peak at all, so the limiting acts inside the loop.

## 4. The filter EG2 and MG depth laws

`results.json` → `depth_laws`, `laws.LP_*_depth_*` and `laws.HP_*_depth_*`; `mod_tracks.png`, `mod_laws.png`. REV 1, CUTOFF 2, PEAK 10. b and c are in octaves per volt at the jacks: EG2 OUT unloaded, MG triangle OUT as read.

| Mark | LP b (EG2) | LP c (MG) | LP rms | HP b (EG2) | HP c (MG) | HP rms | Tracked: s of the 8 s gate; EG2 range | Pitch at EG2 = 5.0 V, MG = 0 (LP / HP) |
|---|---|---|---|---|---|---|---|---|
| 2 | 0.0862 | 0.0724 | 1.2 cents | 0.0830 | 0.0792 | 1.4 cents | 7.9 s; 0.34–5.05 V | 54.2 / 54.4 Hz |
| 4 | 0.1847 | 0.1706 | 3.8 | 0.1817 | 0.1705 | 4.7 | 7.8–7.9 s; 0.34 (LP), 0.37 (HP)–5.05 V | 53.8 / 54.0 Hz |
| 6 | 0.2747 | 0.2561 | 4.5 | 0.2786 | 0.2507 | 6.1 | 7.6–7.8 s; 0.49 (LP), 0.38 (HP)–5.05 V | 53.4 / 53.7 Hz |
| 8 | 1.051 | 0.919 | 9.3 | 1.015 | 0.927 | 14.5 | 4.8 s; 2.81 (LP), 1.93 (HP)–5.05 V | 52.6 / 52.9 Hz |
| 10 | 1.870 | 1.758 | 7.8 | 1.844 | 1.728 | 15.7 | 3.4 s; 2.62 (LP), 3.08 (HP)–5.05 V | 53.5 / 53.7 Hz |

- **LP and HP have the same depth laws.** b agrees within 4 % at every mark. c agrees within 2.2 % from mark 4 up, and within 9 % at mark 2.
- **The knob law is strongly non-linear.** Relative to mark 10, c is 0.04, 0.10, 0.15, 0.53 and 1 at marks 2 to 10. Marks 2 to 6 add about 0.045 octave per volt a mark; marks 6 to 8 add 0.33 a mark, and marks 8 to 10 add 0.42. The pots look like audio-taper (log) pots, but that is a reading of the shape (judgement). At mark 10 the ±2.6 V MG swings the filter by ±4.5 octaves, and EG2's 5 V swing spans 9.3 octaves.
- **EG2 and MG act through nearly equal paths.** Per volt at the jack, b is 1.05 to 1.19 times c. Per volt of EG2 REV OUT, which swings 1.082 V per EG2 volt, the ratio is 0.97 to 1.10 at every mark (`eg2_rev_fit.b_rev_over_c`).
- **Fit quality.** The residual is 1.2 to 6.1 cents rms at marks 2 to 6, and 7.8 to 15.7 cents at marks 8 and 10, where the pitch covers 25 Hz to 1.26 kHz.

**Cross-check of a against round 1's base pitch: a does not match, and that is a finding, not a fault.** The fitted a, the pitch at EG2 = 0 V and MG = 0 V, is 40.2, 28.3, 20.6, 1.4 and 0.08 Hz (LP, marks 2 to 10). That is 483 to 11208 cents under round 1's `SELF-LP02` (53.16 Hz, depth knobs at 0).

What the depth knobs leave unchanged is the pitch at the top of EG2. Solving the fit for where it meets round 1's base pitch puts EG2 at 4.67, 4.91, 4.97, 5.02 and 5.00 V (LP), and 5.92, 5.48, 5.34, 5.12 and 5.05 V (HP). The low marks scatter because b is small there, so a 50-cent difference in setting CUTOFF 2 moves the crossing by half a volt. From mark 6 up, every value lies within 0.35 V of 5.0 V.

EG2 REV OUT crosses 0 V at EG2 = 5.000 V (`eg2_rev_vs_eg2`: EG2 REV = 5.409 V − 1.082 × EG2, residual 4 mV rms). The same fit made against EG2 REV OUT has its intercept at 52.6 to 54.4 Hz at every mark, for both filters:

- **LP:** −19 to +34 cents of `SELF-LP02`.
- **HP:** −141 to −92 cents of `SELF-HP02`. The HP difference is consistent with CUTOFF 2 being set a tenth of a mark differently in round 2 (round 1's HP step at marks 1–2 is 1397 cents a mark); judgement.

So the K-2's filter EG2 modulation is zero at the top of EG2 (5.0 V) and pulls the cutoff down below it. Equivalently, the cutoff moves by −k·(EG2 REV) with k equal to the MG depth per volt. With SUSTAIN 10, the cutoff during the held note is the knob's own value, and the EG2 knob sets how far below that it starts and ends. The EG2 REV reading is a description of the measured law (judgement), not a traced circuit.

**Lag.** The best τ is 0.0 or 0.5 ms in every take. At marks 8 and 10 the residual rises by 8 to 19 cents for each millisecond of τ away from that, so any delay between the CV at the jacks and the filter's pitch is under 0.5 ms. Fitting the rising and falling halves of the MG separately gives c within 0.5 %, so there is no hysteresis. Where both are tracked over more than 0.5 V (marks 2 to 6, and HP 8), the attack and release give b within 1.5 % of each other. HP 8 gives 1.049 from the attack and 0.989 from the release.

**Linearity.**

- **Marks 2 to 6.** Adding EG2² and MG² terms changes b and c by under 3 % and lowers the residual by about 0.5 cent at most. The mean residual in 0.5 V bins is within ±6 cents of zero across EG2 (0.3–5 V) and MG (±2.6 V). The one exception is HP 6, where two EG2 bins in the release (2.0–3.0 V) sit 9 and 17 cents low. The MG residual bows slightly: down to −6 cents at the extremes and up to +3 cents near 0 V.
- **Marks 8 and 10.** The departure is larger but still small for 5 octaves. The lowest tracked octave (25–50 Hz at mark 8, 50–100 Hz at mark 10) sits 14 to 21 cents below the fit. The octaves above it sit −7 to +10 cents off, and the cycles over 800 Hz 2 to 4 cents below. The quadratic MG term is 0.008 to 0.011 octave per V², and c moves about 2 % with it.
- **b at marks 8 and 10 is the least certain number in the table.** There, the tracked EG2 covers only 1.9 or 2.6 to 5.05 V, mostly the sustain at 5.05 V. Adding EG2² moves b to 1.35 (LP 8), 2.03 (LP 10), 0.92 (HP 8) and 1.44 (HP 10). So b at 8 and 10 carries about ±25 % (judgement), while c is fixed within 2 %. The EG2 REV fit, which needs no extrapolation to 0 V, gives b/c of 0.98 to 1.06 at these marks. Taking b ≈ 1.08 × c (per EG2 volt) is the better-supported value there.

**How much was tracked, and what was excluded.**

- **Marks 2 to 6.** 7.6 to 7.9 s of the 8 s gate is used, and the release is followed down to an EG2 of 0.34 to 0.49 V.
  - The first 0.14 to 0.43 s of the attack is lost because the VCA, gated by EG2, is still more than 30 dB down.
  - The release is followed until the level falls 30 dB under the sustained level, at 12.4 to 12.9 s (EG2 0.34 to 0.49 V). The oscillation stays visible a little longer, to about 13.3 s (−47 dBFS at an EG2 of 0.27 V in `MOD-HP-02`), but that tail is not used.
  - Nothing is out of band; the lowest pitch used is 25.4 Hz.
- **Marks 8 and 10.** The oscillation leaves the band at the bottom; nothing reaches the top (the highest is 1.26 kHz).
  - Only 4.8 s (mark 8) and 3.4 s (mark 10) of the gate are used.
  - The model puts the pitch under 25 Hz for 27 to 29 % (mark 8) and 37 % (mark 10) of the held note, the MG's negative half. In those stretches the main path's low-frequency roll-off and the cycle detector lose the oscillation (`mod_tracks.png`: grey points).
  - The lowest EG2 tracked is 2.81 V (LP 8), 1.93 V (HP 8), 2.62 V (LP 10) and 3.08 V (HP 10). Below that, in both attack and release, the pitch is under 25 Hz.
  - The band test uses the fitted model, so this cut does not bias b or c.

## What it implies for the emulation

1. **The REV 2 high-pass dial** is a target in its own right. It runs 1389 cents a mark from 5 to 8 and 1286 fitted over 2 to 8, with a floor at 33–38 Hz at marks 0 and 1 and a bend at 9 and 10. It follows the REV 2 low-pass at the ends (marks 0–2 and 9) and runs 60 to 320 cents below it from mark 3 to 8. D97 fitted only the REV 2 low-pass at marks 6 and 8. VR1 and the REV 2 HP summing can be fitted to `laws.REV2_HP_CUTOFF_selfosc_hz`.
2. **The REV 2 high-pass at PEAK 0 is first order** with its corner at the oscillation frequency, and first order below the peak at PEAK 7 too. A textbook 2-pole high-pass does not describe it. The test is an AC sweep of the REV 2 build at HP 6 and 8, PEAK 0 and 7, against `R2-SW-HP06-pk0`, `-HP08-pk0` and `-pk7`.
3. **The REV 2 PEAK law** reaches 1/Q = 0 at about 8.0 (HP) and 8.5 (LP). The HP oscillates alone from PEAK 8 and the LP from PEAK 9. Its 1/Q flattens towards zero instead of falling straight. Per-mark 1/Q and peak heights are in `laws.REV2_*_PEAK_at_CUTOFF6_*`, for refitting VR2 and the REV 2 PEAK law.
4. **REV 2's resonance compresses by 8.7 (LP) and 11.0 dB (HP) at PEAK 7, 2 V p-p,** against the KLM-307 bench's prediction of little change. The driven output saturates at about −6 dBFS, 3.7 to 3.9 dB above REV 2's own oscillation level. An emulation needs a REV 2 limiter whose driven ceiling sits about 4 dB above the oscillation amplitude, which REV 1's single clamp does not provide. It also needs the HP's even-order and the LP's odd-order character.
5. **Filter EG2 and MG depth.**
   - The law per volt at the jacks is in `laws.{LP,HP}_{EG2,MG}_depth_oct_per_v`: 0.07–0.09, 0.17–0.18, 0.25–0.28, 0.92–1.05 and 1.73–1.87 octaves per volt at marks 2 to 10. It is the same for LP and HP, and nearly the same for EG2 and MG.
   - EG2's contribution is zero at the top of EG2 (5.0 V), not at 0 V. A model that adds b·EG2 to the cutoff will sit 9 octaves too high at full EG2 depth during the held note. The modulation has to be referenced to EG2's top (−k·EG2 REV).
   - The pitch follows both controls with no measurable lag (under 0.5 ms) and is exponential within ±6 cents (marks 2–6) and about ±20 cents over 5 octaves (marks 8–10).

## Anything that looks wrong

- **The REV 2 HP mark 9 frequency equals round 1's REV 2 LP mark 9 within 0.07 cent** (11513.10 against 11512.63 Hz). That is improbable for two hand-set knobs, and this data can't explain it.
- **REV 2 HP mark 6 sits 196 cents under the 2→8 line.** It is the only mark measured from a sweep take.
- **The HP CUTOFF 2 takes of round 2 run 90 to 140 cents below round 1's `SELF-HP02`.** The LP agrees within 34 cents. The likely cause is setting the knob by hand again (judgement).
- **b at depth marks 8 and 10 is poorly constrained** (±25 %, section 4), because the oscillation leaves the band whenever EG2 or the MG pulls it under 25 Hz.
- **The MG loading was not measured.** If the MG triangle OUT is loaded like EG2 OUT (0.7 %), c would be about 0.7 % lower. The EG2 REV OUT loading was not measured either.
- **The REV 2 LP PEAK 3 fit gives the same Q as PEAK 2** (0.73) with a worse residual (0.8 dB, 10.6°). The fit window moves from the corner to a 0.9 dB peak there. "Q from height" (0.95) is the better figure at PEAK 3.

## How to reproduce

```
cd session-2026-11-23/analysis/r2-filter
python3 run_all.py        # about 40 s: analyse.py with /tmp/ms20ui/venv/bin/python, then plots.py with /usr/bin/python3, both under nice -n 10
```

The scripts:

- **`r2common.py`**: imports round 1's `common`, `ess`, `selfosc` and `sweeps` with bytecode writing off, so nothing is written into `../filter` or the session folder. It adds ES-6 volts on every input and the EG2 loading factor.
- **`selfosc_r2.py`**: REV 2 HP self-oscillation, and the quiet-stretch tones of the PEAK 8–10 sweep takes.
- **`sweeps_r2.py`**: REV 2 responses, the added high-pass models, compression, peak output, and the main-to-ES-6 time base.
- **`track.py`**: the cycle-by-cycle pitch tracker.
- **`mod.py`**: the depth-law fits, the τ scan, the linearity checks and the EG2 REV parametrisation.
- **`analyse.py`**: comparisons with round 1, plus `results.json` (with `laws`) and `curves.npz`.
- **`plots.py`**: the PNGs.

They read the takes, `manifest.jsonl`, `es6-cal.json`, `es3-meter.json`, `stages23.py` and `../filter/results.json` and `curves.npz`. None of them opens an audio or MIDI device.
