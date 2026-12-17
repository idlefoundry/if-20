# The hardware reference's session of 2026-11-23

The second session at the owner's Behringer K-2 MK II (D122: the default sound is this clone's calibration). It follows `reference-session-2-plan.md` and `docs/work/clone-session-3-plan.md`, both widened in scope.

- **211 staged takes** in about 4 hours on one patch, every take checked and passed.
- **Recorded on every take:** the K-2's main audio and eleven DC channels on two ES-6 modules: both EG outputs and their REV outputs, KBD CV and TRIG, both MG outputs, WHITE and PINK noise.
- **The rig was calibrated against one meter.** The meter calibrated the ES-3, the ES-3 calibrated every ES-6 input used, and the ES-6 measured the K-2.
- **The known-input takes drive EXT SIGNAL IN from the ES-3,** with a sample-exact copy of the drive on ES-6 B2.

The capture project is `~/Code/MS20 Reference 2026-11-06` on the Mac, branch `session-2026-11-23`:
- `cc45c97` holds the manifest, notes, tools and pictures.
- `03a24c8` holds the 228 WAVs.
- `117d6a0` holds the loading check.
- `8c3fe99` holds the analysis.

Every take's full panel, program and checks are in that project's `session-2026-11-23/manifest.jsonl`.

The measurements are in three sections beside this file:
- [`reference-2026-11-23/oscillators.md`](reference-2026-11-23/oscillators.md): VCOs, keyboard, portamento, mixer, MG, noise and voices.
- [`reference-2026-11-23/envelopes.md`](reference-2026-11-23/envelopes.md): EG1, EG2 and the VCA.
- [`reference-2026-11-23/filters.md`](reference-2026-11-23/filters.md): both filter types.

Their numbers are in the `*-results.json` files beside them. The scripts that produced them are in `scripts/calibration/reference-2026-11-23/`; they run on the Mac against the capture project.

## The rig

- **Interface:** MOTU 828ES at 48 kHz. The K-2's rear main OUT goes to Analog 1, at the same trim (+20 dB) as 2026-11-06.
- **DC inputs:** two ES-6 modules over ADAT.
- **DC drive:** an ES-3, used for calibration and for the known input.
- **Calibration:**
  - The meter read ES-3 outputs 1 to 4 at ±8 V: gains 1.0044 to 1.0144, offsets +5 to +25 mV.
  - Each ES-6 input was then calibrated by an ES-3 staircase from −8 V to +8 V in 2 V steps: full scale 10.41 to 10.53 V, linearity residual at most 0.43 mV, no DC-blocking droop.
- **Loading:** the ES-6 loads EG2 OUT by 0.7%. EG2 OUT read 5.013 V on the ES-6 against 5.05 V on the meter with the lead off.
- **Drift over the session:** pitch moved −0.2 and +0.1 cents, level 0.1 dB, and EG peaks agree to within 0.01% between the session's first and last check takes.
- **Against 2026-11-06:** the open take is within 0.1 cent and 0.34 dB, with the same waveform.

## What it found

### Oscillators and keyboard

- **Pitch:** VCO 1 at 8' is 259.844 Hz at MIDI 60, within 0.4 cent of 2026-11-06. It follows KBD CV at 130.05 Hz/V within 0.5 cent.
- **KBD CV:** the nominal Hz/V law (1 V at MIDI 48) × 1.00024, minus 2.3 mV, within 0.4 mV at every key. On the clone the keyboard CV is a converter, not a divider, so this session can't inform D14.
- **VCO 2** is 36.7 cents under VCO 1 at PITCH centre.
- **VCO 2's pulse (D89, D94, D123):** duty = 5.22% + f × 23.3 µs, which is 450 µs at 127 Hz and 64 µs at 1283 Hz. A fixed comparator threshold can't give a width that grows with pitch. The approved 20 kΩ option gives 4.8% at 500 Hz, against the clone's 6.25%.
- **VCO 2's saw (D90):** level with VCO 1's at every LEVEL mark, within 0.4 dB. The 100 kΩ option is confirmed.
- **PW:** the narrow duty is 52.2 − 5.85 × mark %, held at a square at mark 0 and gone by mark 8.9. PWM IN's law wasn't measured (the take had PW at 0).
- **Portamento (D119, D120):** a single RC lag on the Hz/V CV, the same up and down. τ is 8.8 ms at mark 1, 61.7 ms at 5 and 474 ms at 10. Mark 0 is a 1.2 ms slew. The dial has two slopes, with its knee between marks 6 and 7.
- **Mixer:** both LEVEL pots follow one two-slope audio taper, within 0.3 dB of each other. Mark 5 is −14.6 dB under mark 10.
- **MG:**
  - Triangle ±2.6 V; square 0 to +4.94 V.
  - Frequency 0.093 Hz at mark 0, 10.1 Hz at 5 and 20.5 Hz at 10, nearly linear in Hz from mark 2 to 9.
  - WAVE moves from a falling ramp to a rising one.
- **Noise:**
  - WHITE is 0.472 V rms, flat and Gaussian.
  - PINK is WHITE through a single pole at 38.6 Hz, falling 6 dB per octave, not 3. The drawing's pole is at 32.9 Hz.

### Envelopes and VCA

- **One knob law for every EG time control (D121).** EG1's attack, release and DELAY, and EG2's attack, decay, release and HOLD, all change by the same ratio from mark to mark, within a few per cent.
  - As a share of each knob's full range, the median position is 0.017, 0.055, 0.092, 0.126, 0.148, 0.175, 0.354, 0.646 and 0.912 at marks 1 to 9.
  - It's flat over marks 3 to 6 and steep over 6 to 8.
  - Mark-10 times:
    - EG1: attack τ 5.98 s, release τ 6.86 s, DELAY 6.62 s.
    - EG2: attack 63% in 4.0 s, decay τ 9.9 s, release τ 9.6 s, HOLD over 11 s.
- **Levels and SUSTAIN:**
  - EG1 tops out at 4.88 V.
  - EG2's SUSTAIN 10 is 5.012 V loaded and 5.05 V unloaded.
  - SUSTAIN is close to linear, at about 0.52 V per mark.
- **D91:** EG2's attack ends at 4.80 to 4.84 V, about 95% of the sustain top; at mark 0 it overshoots to 4.97 V. The drawing holds a 4.93 V top and peaks near 5.4 V, so most of the difference is the attack's threshold. That's option (b).
- **SUSTAIN behaves as a pot with source resistance in the decay path.** DECAY 0's fall slows from 6.6 ms at SUSTAIN 0 to 38 ms at marks 5 to 7.
- **Timing:** EG2 starts 7.39 ms after the gate in every take (±3 µs), while EG1 starts within 0.08 ms.
- **REV outputs:**
  - EG1 REV is 4.876 V − EG1.
  - EG2 REV is 1.074 × the sustain level − 1.085 × EG2, so it follows the sustain level.
- **VCA (D96, D97):**
  - The gain is linear in EG2 volts from about 1 V to 5 V, with a soft threshold below 1 V (−42.7 dB at 0.27 V). It isn't exponential.
  - Gate-off leakage is about −81.6 dB.
- **EG1 at mark 0** agrees with 2026-11-06: attack 10–90% in 2.654 ms, against 2.646 to 2.667 ms then.

### Filters

- **Self-oscillation at PEAK 10, at every CUTOFF mark** (31 takes, nothing driving):
  - REV 1 LP: 53.2, 320, 1536 and 8696 Hz at marks 2, 4, 6 and 8.
  - REV 1 HP: 57.4, 287, 1264 and 8202 Hz.
  - REV 2 LP: 32 Hz to 15.4 kHz.
  - Marks 0 and 1 rest on a floor near 20 Hz (REV 1) and 32 Hz (REV 2).
- **D87 against the self-oscillation:**
  - It holds where it was fitted. From mark 5 to 8 the dial moves 1450 cents a mark (LP) and 1510 (HP), against 1447 and 1507 on 2026-11-06.
  - The D87 build's ngspice oscillation (`docs/realtime/fidelity.md`) is within −15 and +17 cents at LP 6 and 8, and +80 and −121 cents at HP 6 and 8.
  - **It doesn't hold below mark 5:** 252 cents flat at LP 4, and about 300 cents flat at HP 2 and 4. The K-2's dial bends, which a 430 kΩ sum with a linear pot can't follow.
- **Shapes at PEAK 0:**
  - The low-pass is a low-Q two-pole (Q 0.26 to 0.34), −3 dB at about 0.42 × the oscillation frequency.
  - The high-pass's skirt is first-order: at most 6 dB/oct, −3 dB about an octave above the oscillation. That skirt is what 2026-11-06 read as the high-pass "losing its top"; there's no separate loss.
- **Resonance: a PEAK law sets the height, and a limiter sets the ceiling.**
  - At 0.3 V p-p, PEAK 7 stands 11–12 dB (LP) and 13 dB (HP) above the passband, against the drawn circuit's 21 and 20 dB.
  - 1/Q falls linearly with the mark and reaches zero at 8.6, and the filters start to oscillate unprompted from PEAK 8 to 9. The drawn circuit starts between 7 and 8.
  - At 2 V p-p the peak loses 6.4–7 dB (LP), 9–10.5 dB (HP) and 8–9 dB (REV 2).
  - The high-pass's peak output then sits exactly at its own self-oscillation level, so one limiter bounds both.
  - REV 2 compresses too, against the KLM-307 bench's prediction.
- **The shut low-pass's −40 dB floor (2026-11-06)** doesn't appear with the external input: below −52 dB (REV 1) and −63 dB (REV 2). It was probably VCO signal bypassing the filter, but no take here tests that.
- **The open path from EXT SIGNAL IN** rolls off to −3 dB near 10 kHz in both types. At 2 V p-p it compresses 1.4 dB; REV 1 has −40 dB of second harmonic already at 0.3 V.

## The calibration `REFERENCE_2026_11_23` (proposed; the owner's answers below)

As D87 and D97 did, each difference becomes a part, trim or law in the circuit and the model together. Each is a recorded departure beside the drawing, which stays the transcription's default build. The fits are ngspice runs of the isolated blocks against the tables above.

1. **Knob laws as typed tapers on the reference build** (the council's fix reads each build's taper). Recommendation: yes, all of them.
   - one taper for every EG time pot (EG1: 3; EG2: 4)
   - the two LEVEL pots
   - PW
   - PORTAMENTO
   - MG FREQ
   - both PEAK pots: the 1/Q line, with onset at 8.6
2. **The cutoff below mark 5 (D87). Options:**
   - (a) refit D87's resistor and trim over marks 2 to 8;
   - (b) a measured CUTOFF pot taper with D87 kept;
   - (c) a per-mark correction table in the model only.

   Recommendation: (b). A taper is what bends a dial, and D97 fixed the marks as positions. (a) is the check that a resistor alone can't do it. (c) would split the model from the circuit.
3. **D91: option (b),** the attack's threshold (R181, R176, R182), fitted to 4.80–4.84 V at a 5.05 V sustain top, with D35's R169 kept. Recommendation: (b), as the voltmeter reading D94 waited for shows.
4. **VCO 2's pulse (D89, D94):** refit the option against the duty at two pitches; the pitch-proportional 23 µs points at the comparator's response. If a single resistor can't do it, the comparator's slew becomes part of the option. Recommendation: refit.
5. **PINK noise's pole.** The drawing also makes PINK with a single pole (`docs/circuit/noise.md`), but at 32.9 Hz against the clone's 38.6 Hz. Recommendation: on the reference build, move the pole to 38.6 Hz by one capacitor value. The difference is small, but D122 makes the clone the default.
6. **The VCA:** test `circuit::Vca::Early` and `Klm307` against gain-versus-EG2-volts. This is the worker's work; the result goes to the owner if neither fits.


**The owner's answers (2026-11-23, evening).** The owner chose every recommendation:

- **1:** measured laws on every knob listed, plus the knobs round 2 measures (FM MG and FM EG1 depth, the four filter MG and EG2 depths, PWM depth with the jack in, VCO 2 PITCH).
- **2:** option (b), a measured CUTOFF pot taper, with D87 kept.
- **3:** option (b), the attack threshold.
- **4:** refit VCO 2's pulse against two pitches (adding the comparator's slew if one resistor can't do it), and move PINK's pole to 38.6 Hz.

These go to the lead for `docs/decisions.md`. Work on the reference build starts from them.

## Gaps (a short follow-up session could close them)

- PWM IN's law: ramp takes at PW 5 and PW 10.
- REV 2's high-pass and REV 2's PEAK law. VR1 and the REV 2 PEAK law can't be refit from this session.
- The FM switch with an FM depth up.
- VCO 2 PITCH at more marks.
- MG FREQ mark 0 in a longer take.
- HOLD at marks 9 and 10 in a longer take.
- Whether HOLD counts from gate on or gate off.
- The clone-session-3 plan's internal probe points: VCO 2's saw and threshold, and the cutoff control voltages. None was taken; the session stayed on the panel jacks.
- EG1's and the other outputs' loading: only EG2 OUT was metered open.
- The K-2 above MIDI 90.
- The ES-6 absolute zero to better than about 5 mV: whether KBD CV's −2.3 mV is real.
