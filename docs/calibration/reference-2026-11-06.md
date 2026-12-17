# The hardware reference, session of 2026-11-06

What the owner's hardware reference (D79, D80) recorded on the evening of 2026-11-06, what it says, and
how its filters compare with the drawn circuit in ngspice. Written overnight on the
owner's instruction ("start using this data for tuning our emulation ... do the best you can with the
data you've got"). **Nothing in the transcription, the trims or the factory procedure has been
changed.** The filter adaptation below is a proposal for the owner (D79: the service-manual
transcription stays the baseline; adaptations are documented and proposed).

## The session

Eighty staged takes, all complete (no dropped or late MIDI, no overruns, no clipping), at 48 kHz, 32-bit
float, 15 mono inputs at once:

| Block | Takes | What moved |
|---|---|---|
| EG2 diagnostic (D82, D83) | 3 settings, A taken twice | EG2 hold / attack / decay / sustain / release 0/0/0/10/0, 0/0/5/5/5, 5/0/5/5/5 |
| Filters, FILTER TYPE REV 1 | 44 | LP CUTOFF every mark 10 to 0 at PEAK 0, 0 to 10 at PEAK 7; HP CUTOFF every mark 0 to 10 at PEAK 0, 10 to 0 at PEAK 7 |
| Filters, FILTER TYPE REV 2 | 24 | the same at even marks (the owner's choice for time) |
| Oscillators | 6 | VCO 1 triangle, saw, pulse (PW straight up); VCO 2 saw, square, pulse |
| Envelopes | 3 | fast; EG1 attack/release 5 and EG2 attack 5; EG1 release 5 and EG2 decay/sustain/release 5/5/5 |

**The rig.** Main audio from the reference's rear output into the 828ES rear analogue input 1, its
trim raised from 0 to +20 dB after the first EG2 take (that take's audio is 20 dB lower; its control
signals are good). EG1 OUT, EG2 OUT, EG1 REV OUT, EG2 REV OUT, KBD CV OUT and MG OUT into ES-6 inputs 1 to
6 (DC-coupled; DC coupling confirmed by the REV outputs' steady level and EG2's held plateau). **Not
calibrated in volts**: the ES-6 readings are full-scale units, so envelope levels are ratios and times.
MIDI from the 828ES on channel 1 plays the notes; nothing is patched into the reference.

**The home panel** (every take is written as its departures from it): VCO 1 saw, 8', VCO 1 LEVEL 5,
VCO 2 LEVEL 0, every modulation depth 0, SYNC and FM off, HP CUTOFF 0, LP CUTOFF 10, both PEAKs 0,
FILTER TYPE REV 1, EG1 0/0/0, EG2 0/0/0/10/0, VOLUME 10, MG at its middle positions. The owner set each
stage by hand from a picture of the panel mock-up with the controls to move ringed
(`docs/panel-mock/index.html#stage=...`, branch `w/panel-mock`).

**Where the data is.** The capture project on the Mac (`~/Code/MS20 Reference 2026-11-06`, committed at
`f4de54b`: every WAV, each take's receipt with its panel, what moved and the WAV hashes, and the stage
pictures) and its copy on the lab share,
`/mnt/lab/artifacts/ms20/calibration/session-2026-11-06/`. The measurements are in
`docs/calibration/reference-2026-11-06/` and the scripts in `scripts/calibration/reference-2026-11-06/`.

**Which revision is the circuit.** The transcription is the early production with the Korg35 filters
(D3). The reference's FILTER TYPE switch calls its two filters REV 1 and REV 2; REV 1 is taken to be the
Korg35 type and is the one compared with the circuit below. REV 2's takes are measured and kept for a
possible second revision.

## The filters

**Method** (`analyze_reference.py`). Each filter take holds one knob at one mark while VCO 1's saw
plays MIDI 60 (259.84 Hz) for 3 s (22 s in the first). The filter's response at the note's 76
harmonics up to 20 kHz is the take's harmonic amplitudes over those of the open take of the same
FILTER TYPE (HP 0, LP 10, peaks 0), each harmonic fitted by least squares over 2.5 s. Harmonics within
four times the noise, or more than 32 dB down, are left out: with the low-pass shut the response stops
falling at about 40 dB down at every harmonic (see "Still differs").

**The circuit** (`crates/ms20-lab/examples/filter_ac.rs`, ngspice 47 on the Linux workstation). The isolated
filter bench (`filters::deck`, both filters, ideal rails) with its source replaced by an AC
source at the high-pass input, an operating point, and an AC sweep of the low-pass output, relative to
the same bench's open setting. A mark m is the cutoff pot's electrical fraction m/10 (the transcription's
linear B tracks; no law is inferred). This is small-signal: the reference's resonant takes are driven
hard by a full saw, so peak heights cannot be compared (below); peak frequencies and the PEAK 0 shapes
can.

### What the drawn circuit gives, at its factory trims

The reference's REV 1 filters sit about half an octave above the circuit at the same mark, and move
faster across the dial. At PEAK 7 the resonant peak (interpolated between harmonics):

| Mark | LP, reference | LP, circuit (factory) | HP, reference | HP, circuit (factory) |
|---|---|---|---|---|
| 5 | 686 Hz | 516 Hz | 576 Hz | 528 Hz |
| 6 | 1519 Hz | 1140 Hz | 1305 Hz | 1140 Hz |
| 7 | 3632 Hz | 2460 Hz | 3215 Hz | 2460 Hz |
| 8 | 8316 Hz | 5309 Hz | 7768 Hz | 5309 Hz |

The reference moves 1447 cents a mark (low-pass) and 1507 (high-pass) between marks 5 and 8; the drawn
circuit 1326 and 1332. At PEAK 0 the reference's corner (-10 dB) is 1.33 to 1.37 times the circuit's at
LP marks 4 to 7.

### A trim alone does not fit

The cutoff trims (VR8 low-pass, VR7 high-pass; factory 0.3804 and 0.3793, set by the service manual's
500 Hz self-oscillation at CUTOFF 5) were swept from 0.20 to 0.80. The best single trim leaves the
circuit 110 cents high at mark 5 and 203 cents low at mark 8 (low-pass, VR8 0.475; rms 131 cents), and
the high-pass the same way (VR7 0.425, rms 203 cents): a trim moves the whole dial, and the reference's
dial is steeper.

### Trim and the dial's summing resistor fit together

The cutoff knob's wiper reaches the control amplifier's sum through R129 (low-pass) and R91 (high-pass),
both drawn 470 kΩ. A smaller resistor gives the knob more octaves. Swept together with the trim (390k,
430k and 470k; the trim continuously, from 400-points-a-decade sweeps):

| Filter | Resistor | Trim | rms, PEAK 7 peaks at marks 5 to 8 | Circuit, cents a mark | Reference |
|---|---|---|---|---|---|
| Low-pass | R129 470k (drawn) | VR8 0.4749 | 140 cents | 1326 | 1447 |
| Low-pass | **R129 430k** | **VR8 0.4491** | **36 cents** | 1439 | 1447 |
| Low-pass | R129 390k | VR8 0.4188 | 146 cents | 1573 | 1447 |
| High-pass | R91 470k (drawn) | VR7 0.4376 | 200 cents | 1332 | 1507 |
| High-pass | **R91 430k** | **VR7 0.4115** | **80 cents** | 1446 | 1507 |
| High-pass | R91 390k | VR7 0.3807 | 94 cents | 1581 | 1507 |

430 kΩ is an E24 value, 8.5 % below the drawn 470 kΩ, and the same in both filters. The high-pass
would prefer a little lower (about 410 kΩ); 430k is within its error.

Checked on all 44 REV 1 takes at once (`compare_final.py`, `filters_factory_vs_fitted.json`), the
fitted pair lowers the median rms difference over the usable harmonics at marks 3 to 9 from 5.6 to
3.4 dB at PEAK 0 and from 8.9 to 6.4 dB at PEAK 7. The resonant peaks then sit within a few per cent of
the reference's at marks 5 to 8 of both filters (for example LP mark 7: reference 3632 Hz, fitted 3614,
factory 2460).

**What this does not settle.** The data cannot tell a smaller summing resistor from the reference's
dial being printed over more travel, or its pot's law being steeper: each multiplies the octaves per
mark. They fit equally; only a measurement of the knob (photographs of its marks against its travel, or
the CUTOFF jack's voltage at each mark) separates them. Nor can a hand-set mark be trusted to better
than about a tenth of a mark, which here is about 150 cents; the 36 and 80 cents left are within that.

### Proposed, and applied

**Applied (D87, owner, 2026-11-07):** item 1 with the resistors. R91 and R129 at 430 kΩ and VR7 0.4115,
VR8 0.4491 are `circuit::Build::REFERENCE_2026_11_06` with `Trims::REFERENCE_2026_11_06`, beside the drawing
(still the default). Sweep them with `filter_ac --reference`; `run_ac2.sh`'s sed edit is no longer needed for
430 kΩ.

1. **Calibrate the filters' cutoff to the reference**: VR8 0.4491 and VR7 0.4115 as calibrated trims
   beside `Trims::FACTORY` (which stays, with the service manual's checks), and the knob's extra range
   as either R129 and R91 at 430 kΩ (a recorded deviation from the drawing) or as a law on the CUTOFF
   knobs (the reference's marks at about 1.09 times the drawn travel from the trim's centre). The
   recommendation: the resistors, if a knob measurement does not show the dial to be the cause; they
   are one standard value, the same in both filters, and keep the panel's marks meaning the pot's
   travel.
2. **Measure the PEAK knob and the resonance at the reference's drive** before any change to the
   resonance: see "Still differs".

## Still differs

- **Resonance height.** At PEAK 7 the reference's peak stands 10 to 19 dB above its open response; the
  circuit's small-signal peak 21 to 25 dB. **Driven by the takes' signal (2026-11-07, below), the
  calibrated circuit's peak falls to the reference's at LP 6 to 8 and HP 4, 6 and 7, within 2.3 dB**: the
  saturation at the drawn drive explains the height. Whether the reference's drive is the drawn one, and
  how much is a PEAK law instead, takes PEAK at more marks and two levels (the next session).
- **The floor with the low-pass shut.** At LP marks 0 to 2 the reference's response flattens at about
  40 dB below the open note at every harmonic; the drawn circuit keeps falling (55 dB and more). Signal
  reaches the reference's output around the filter (its own feedthrough, or the board's). Not
  investigated.
- **The high-pass's top end.** From HP mark 7 up, the reference's response falls 5 to 10 dB above
  8 kHz relative to its open take, which the circuit does not do; this also pulls a fit of the PEAK 0
  shapes towards a higher VR7 (0.65) than the resonant peaks support. Not explained. The drawn drive
  does not explain it (2026-11-07: above 8 kHz at HP 7, the reference -8.1 dB, the circuit -1.0 dB at
  small signal and -1.8 dB driven); it also lowers the reference's PEAK 7 peaks at HP 8 and 9.
- **Some takes look misset or are not linear**: HP mark 4 at PEAK 0, in both revisions, falls 11 to
  30 dB above 12 kHz, unlike its neighbours (a knob moved while setting HP?); LP 10 in the first, 22 s
  take is darker above 3 kHz than LP 9 (it was the first take of the block; the open reference is the
  later HP 0 take of the same panel); and the PEAK 7 takes with the peak on the fundamental (LP and HP
  marks 3 to 5) are compressed throughout. Each is excluded from or flagged in the fits.

## The oscillators

`oscillators.json`: MIDI 36, 48, 60 and 72, 3 s each, open filters.

| Take | Cents from equal temperament at 36, 48, 60, 72 | Octaves (cents) |
|---|---|---|
| VCO 1 triangle, saw, pulse | -18, -14, -12, -10 | 1204, 1202, 1201 to 1202 |
| VCO 2 saw, square, pulse | -51, -47, -45 or -46, -45 | 1204, 1201, 1201 |

- Both oscillators track at 1201 to 1204 cents an octave: 2 to 4 cents stretched, most at the bottom.
  VCO 2 sits 33 to 35 cents below VCO 1 with PITCH straight up (MASTER TUNE at its middle).
- **VCO 1's pulse with PW straight up is not a square**: its second harmonic is 2.3 dB and its third
  7.4 dB below the fundamental, a duty cycle of about 22 % (or 78 %). The home panel's "square" was the
  mock-up's guess; PW's law is unmeasured.
- VCO 2's square is a square (even harmonics 42 dB down); its pulse is narrow (harmonics 2 to 8 within
  3 dB of the fundamental).
- KBD CV OUT doubles each octave (0.048, 0.096, 0.191 of full scale a step): an exponential, Hz-per-volt
  output, as its label says.
- Harmonic spectra of every waveform at every note are in the file.

**Against the drawn VCO 1** (`crates/ms20-lab/examples/vco1_pw.rs`: the isolated VCO 1 and mixer
bench, 0.6 s transients so that the saw's coupling settles, harmonics of the mixer's output; the bench
runs at 500 Hz, the reference at MIDI 48, and the shapes are compared relative to each fundamental):

| Harmonic | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|
| Saw, reference (dB re the fundamental) | -5.8 | -9.3 | -11.8 | -13.8 | -15.4 | -16.7 | -17.9 |
| Saw, circuit | -6.0 | -9.6 | -12.1 | -14.0 | -15.6 | -16.9 | -18.1 |
| Triangle, reference | -24.9 | -21.0 | -31.3 | -32.0 | -36.0 | -39.3 | -40.0 |
| Triangle, circuit | -26.1 | -21.9 | -31.3 | -34.6 | -35.8 | -43.9 | -40.4 |
| Pulse, reference (PW straight up) | -2.3 | -7.4 | -20.7 | -16.8 | -12.3 | -13.7 | -21.0 |
| Pulse, circuit at PW 0.45 (duty 0.795) | -2.1 | -6.2 | -14.7 | -24.3 | -13.9 | -12.9 | -15.9 |

- The saw matches within 0.3 dB and the triangle within a few dB, its even harmonics included (both
  triangles are slightly asymmetric in the same way). No change is suggested.
- The drawn PW gives a square at travel 0 (duty 0.537), 0.70 at 0.30, 0.83 at 0.50, 0.98 at 0.75 and no
  pulse at 1 (the threshold above the saw's peak). The reference's pulse with PW straight up matches
  travel 0.43 to 0.45 (duty about 0.78; a duty and its complement give the same harmonics). Straight up
  by eye and one take cannot say whether that is the knob's setting or its law: PW at its printed
  positions is for a later session.

## The envelopes

`envelopes.json`, from the ES-6 (times only; the second, 2 s note is often cut short):

| Setting | EG1 | EG2 |
|---|---|---|
| All times 0 | attack (10 to 90 %) 2.6 ms; release to 37 % 13.4 ms | attack 4.2 ms; release 7.4 ms |
| ATTACK 5 (EG1 also RELEASE 5) | attack 2.07 to 2.12 s; release 1.03 to 1.06 s | attack 0.95 s |
| DECAY 5, SUSTAIN 5, RELEASE 5 (EG1 RELEASE 5) | release 1.06 s | decay to 63 % about 1.15 to 1.23 s (5 and 8 s notes); release 1.44 to 1.46 s; sustain about 0.5 of the peak |

EG1 REV OUT is -1.003 times EG1 OUT on the converter, and EG2 REV OUT -1.08 to -1.09 times EG2 OUT.

**Against the drawn EG1** (`crates/ms20-lab/examples/eg1_times.rs`: the isolated EG1 bench, a 4 s
trigger, 7 s transients; times from the buffer's swing). VR28 (attack) and VR29 (release) are 2 MΩ
A-taper rheostats whose resistance is the track's electrical fraction times 2 MΩ; no law is in the
transcription.

| Track fraction | 0 | 0.10 | 0.125 | 0.15 | 0.175 | 0.20 |
|---|---|---|---|---|---|---|
| Attack, 10 to 90 % | 1.8 ms | 1.44 s | 1.75 s | 2.02 s | 2.24 s | 2.41 s |
| Release, to 37 % | 3.9 ms | 0.68 s | 0.85 s | 1.02 s | 1.18 s | 1.35 s |

- The reference at mark 5 (attack 2.07 to 2.12 s, release 1.03 to 1.06 s) is the drawn circuit at a
  fraction of about 0.155 on both tracks: one law for both, and about where an audio taper's middle
  sits. The circuit's timing (C38 and the tracks) needs no change for this; the knob's law needs the
  other marks (a later session: EG1 and EG2 times at every mark).
- At mark 0 the reference's attack is slower than the drawn circuit's end of track (2.65 against 1.66
  ms, measured with one code on 2026-11-07); its release is not: the 3.9 ms above was the circuit's fall
  alone, from its start. From the gate's end both take 13.4 to 13.8 ms to 63 %, with different shapes
  (see "EG1 at mark 0, measured again").

## The EG2 diagnostic (D82)

`eg2.json`. The same pattern in each take: a 5 s note, retriggers after 20 ms, 200 ms and 2 s gaps, a
brief pair (100 ms notes 20 ms apart), a last 2 s note and a 35 s tail. Every take is back at rest by
its end except the last general-envelope take (EG2's release almost, not quite, finished).

- **A (0/0/0/10/0).** Square to its plateau and back every time; the retriggers start from rest
  (the 20 ms gap is long enough to empty it).
- **B (0/0/5/5/5).** A retrigger starts from where the release had reached: 0.24 after 20 ms, 0.26
  after 200 ms, 0.08 after 2 s (of a 0.475 peak), and the attack restarts from there, every peak 0.475.
  The brief pair's second note starts at 0.43.
- **C (HOLD 5).** As B for the first two retriggers, but after the 2 s and 2.8 s gaps EG2 is still at
  0.25 and 0.18 to 0.20 (B: 0.08, 0.045 to 0.07): HOLD keeps the gate on past the note's end, and its
  delay to the first fall is 120 to 260 ms longer than B's. Its full hold time cannot be read from
  these takes: the decay is still running when the note ends.
- These describe the running unit's behaviour; they do not measure IC22's shared node (D82).

## Added 2026-11-07: resonance at the takes' drive, VCO 2, EG2, REV 2

Written on the owner's instruction of 2026-11-07, from the same takes. Circuit runs on
Linux workstation (ngspice 47, `scripts/ngspice.sh`), kept on the lab share in `circuit-sweeps/2026-11-07-lab-linux/`.
Nothing in the transcription, the trims or the defaults is changed; the proposals are D89 to D91.

### Resonance at the takes' drive

**Method** (`examples/filter_drive.rs`, `run_drive.sh`, `drive_period.py`, `compare_drive.py`). The
calibrated filters (D87) and the VCA, at VOLUME 10 and held open, driven at the high-pass's input by the
circuit's own VCO 1 saw at LEVEL 5 (`vco1_pw 0 saw`, the mixer's output: 0.976 V peak to peak, VR13 at
0.5) repeated at the takes' 259.84 Hz (its 50 us reset kept, its ramp stretched), as one PWL source.
0.45 s with a 1 us maximum step; the last 0.2 s fitted at every harmonic as the takes are, and each
setting over the open setting (HP 0, LP 10, peaks 0) at the same drive. The drive scaled by 0.01 (small
signal), 0.4, 0.5, 1 (the drawn drive) and 2. Checks: the two halves of each window agree within 0.3 dB
at the first 20 harmonics; the small-signal transient agrees with `filter_ac --reference` within 0.76 dB,
the largest at the peak's harmonic, where the AC sweep's 48 points a decade are interpolated.

**PEAK 7, the highest harmonic's response, dB over the open take** (at the signal output; the low-pass's
own output is within 0.6 dB):

| Filter, mark | Reference | Small signal | Drive 0.5 | Drive 1 (drawn) | Drive 2 |
|---|---|---|---|---|---|
| LP 4 | 8.1 | 13.2 | 12.1 | 9.8 | 6.4 |
| LP 6 | 12.2 | 21.3 | 18.5 | **13.4** | 4.2 |
| LP 7 | 11.7 | 21.0 | 17.7 | **11.2** | 2.4 |
| LP 8 | 11.8 | 20.7 | 17.2 | **10.5** | 2.9 |
| LP 9 | 5.5 | 21.8 | 19.1 | 14.2 | 6.7 |
| HP 4 | 11.1 | 24.5 | 16.0 | **11.5** | 6.8 |
| HP 6 | 18.8 | 20.4 | 19.6 | **17.7** | 14.4 |
| HP 7 | 17.6 | 23.2 | 22.2 | **19.9** | 16.3 |
| HP 8 | 10.2 | 22.4 | 21.5 | 19.5 | 15.7 |
| HP 9 | 6.1 | 19.9 | 19.3 | 18.1 | 14.6 |

- **How much of the gap it explains.** At the drawn drive, all of the height: at LP 6 to 8 and HP 4, 6 and
  7 the circuit's peak is within 2.3 dB of the reference's (the small-signal gap there is 1.6 to 13.4 dB,
  9 dB at LP 6 to 8). At half the drive, a third (LP 7: 3.3 of 9.3 dB). LP 9 and HP 8 and 9 sit in the
  reference's loss above 8 kHz ("Still differs"), which the drive does not explain; at LP and HP 3 to 5
  the peak is on the lowest harmonics and the takes are compressed throughout.
- **The shape is not settled by it.** The reference's response looks like a lower-Q filter: its skirts
  below the peak follow the small-signal circuit (LP 7, 10th harmonic: 5.3 dB, small signal 6.3, driven
  3.7) while above the peak the driven circuit fills in (30th harmonic: reference -7.0 dB, small signal
  -10.2, driven -2.4). By rms over every usable harmonic, half the drawn drive fits best (LP 7: 2.6 dB;
  LP 8: 1.9; the drawn drive 4.7 and 3.7; small signal 2.8 and 2.3).
- **What it rests on.** The reference's drive in volts was not measured: LEVEL 5 is taken as VR13's
  electrical 0.5. VCO 2's square against VCO 1's saw (below) says both LEVEL pots give the same fraction
  at mark 5, not what it is. So two explanations remain: saturation at a drive near the drawn one, or a
  PEAK law that gives less resonance at mark 7 (with some saturation). No change is proposed.

**PEAK at every mark** (drive 0.01, 0.4 and 1; * where the output is mostly not the note's harmonics,
the filter oscillating on its own):

| | PEAK 0 | 2 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|
| LP 7, small signal | -0.1 | 1.4 | 6.2 | 8.9 | 12.9 | 21.0 | 35.7* | 26.8* | 43.1* |
| LP 7, drive 0.4 | -0.1 | 1.2 | 5.6 | 8.2 | 11.7 | 18.7 | 38.3 | 28.7* | 32.7* |
| LP 7, drive 1 | -0.1 | 0.9 | 3.9 | 5.4 | 7.5 | 11.2 | 28.0 | 34.0 | 23.8* |
| HP 6, small signal | -0.1 | 3.6 | 8.7 | 11.6 | 15.2 | 20.4 | 17.3* | 22.4* | 21.5* |
| HP 6, drive 1 | -0.8 | 2.5 | 7.4 | 10.0 | 13.3 | 17.7 | 22.4 | 17.5* | 28.3 |

(LP 5 starts to oscillate at the same PEAK; all in `drive_vs_reference.json`.) The drawn filters oscillate on their own from
PEAK 7 to 8 at a linear pot; driven, they lock to the note there. At PEAK 4 and below the drive changes the
peak by 2.3 dB or less; at PEAK 5 to 7 by 3.5 to 10 dB. **So the next session needs PEAK at every mark at two
levels** (LEVEL 5 and 2: at LP 7, PEAK 7 the circuit's two differ by 7.5 dB, a PEAK law by nothing), **PEAK
6 to 10 with no input** (the onset of oscillation, the law's most direct mark), and **LEVEL at every mark
at PEAK 7** (the saturation curve, which gives the drive in volts). That is the plan's "peak" block
(`reference-session-2-plan.md`).

### VCO 2 against the drawn circuit

`examples/vco2_wave.rs` (the isolated VCO 2 and mixer bench at LEVEL 0.5, 8 feet, about 500 Hz; 0.6 s
transients) and `compare_vco2.py`; the reference's MIDI 48 to 72.

| Harmonic, dB re the fundamental | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|
| Saw, reference (MIDI 60) | -6.0 | -9.6 | -12.1 | -14.1 | -15.7 | -17.1 | -18.3 | -19.3 |
| Saw, circuit | -6.0 | -9.6 | -12.1 | -14.0 | -15.6 | -16.9 | -18.1 | -19.1 |
| Square, reference (MIDI 60) | -45.9 | -9.5 | -46.6 | -14.1 | -46.2 | -17.1 | -46.5 | -19.4 |
| Square, circuit | -37.4 | -9.6 | -37.5 | -14.1 | -37.5 | -17.1 | -37.6 | -19.4 |
| Pulse, reference (MIDI 60) | -0.1 | -0.4 | -0.7 | -1.2 | -1.8 | -2.5 | -3.3 | -4.2 |
| Pulse, circuit (drawn) | 0.0 | 0.0 | 0.0 | 0.0 | -0.1 | -0.1 | -0.1 | -0.1 |
| Pulse, circuit with R69 20 kΩ | -0.1 | -0.3 | -0.6 | -1.0 | -1.5 | -2.0 | -2.7 | -3.5 |

- **The saw and the square match.** The saw within 0.2 dB; the square's odd harmonics within 0.1 dB, its
  even ones say a duty within 0.5 % of half in both (the reference's moves from note to note, -33 to -46
  dB).
- **The drawn pulse does not form.** IC6.a compares the saw with R70 and R69's 2.705 V; the saw's peak is
  2.749 V, above the threshold for about 1 % of the period, and the 4558 cannot slew in that time: its
  output dips from 14.0 to 9.7 V and never goes low. At the mixer the drawn pulse is 31.1 dB below VCO 1's
  saw; the reference's is 5.5 dB below, about 5.7 % wide (5.2 % at MIDI 36 to 6.3 % at 72). With R69 at
  20 kΩ (2.50 V; a scratch deck) the circuit's pulse is 4.8 % wide and 6.8 dB below, and its harmonics
  follow the reference's (above); 18 kΩ gives 8.3 % and -4.3 dB. The second service scan
  (`Korg_MS-20_Service_Manual-polynominal.pdf`, page 4) draws the same R70, R69, IC6, R63 and R64: the
  reference departs from the drawing here. A threshold this close to the saw's peak hangs on parts'
  tolerances (D89).
- **The drawn VCO 2 saw is 6.8 dB louder than the reference's**, against everything else. At the mixer,
  relative to VCO 1's saw at the same LEVEL: VCO 1 triangle -1.8 dB (reference -2.2), VCO 1 pulse -0.9
  (0.0), VCO 2 square +1.0 (+1.4), **VCO 2 saw +6.8 (0.0)**. VCO 1's saw reaches VR13 through R4 (100 kΩ);
  VCO 2's is drawn straight to VR14 (`vco2.md`, `mixer.md`). Both scans draw it so (the second, page 4: C12
  to SW-4 directly). A 100 kΩ resistor there, as R4, would make the two saws equal (D90).
- **Applied as options (D94).** `Build::REFERENCE_2026_11_06` now also sets R69 to 20 kΩ and puts
  `SAW2_SERIES_REFERENCE` (100 kΩ, not on the drawing) between VCO 2's saw and SW-4; the drawing stays the
  default. Run through `vco2_wave --reference` (`vco2_reference_build_vs_circuit.json`), VCO 2 against VCO 1's
  saw: saw 0.0 dB (reference 0.0), square +1.0 (+1.4), pulse -6.8 (-5.5), the pulse's harmonics within 0.7 dB
  of the reference's to the 9th. `ms20-lab voice-netlist --reference` includes them.
- Pitch: VCO 2 sits 33 to 35 cents below VCO 1 with PITCH straight up and tracks as VCO 1 (1201 to 1204
  cents an octave); PITCH set by eye cannot say more.

### EG2 against the drawn circuit

`examples/eg2_times.rs` (the isolated EG2 bench under the takes' own notes: the ENV clip's three notes
and the EG2 clip's seven, 2.95 s earlier; 100 us steps), `compare_eg2.py` and `compare_eg2_diag.py`. Both
sides through the same code: analyze_reference.py's `edges`, and the release's delay from the gate's end
to 2 % down with its time constant after it. EG2's buffer `eg2_vca` (IC21) stands for the reference's EG2
OUT, which the drawing does not have (it has EG2 REVERSE OUT only).

| Setting | Reference | Drawn circuit |
|---|---|---|
| All 0: attack 10 to 90 % | 4.2 ms, a straight ramp | 5.15 ms, a straight ramp |
| All 0: release, delay then time constant | 5.8 ms, then 1.38 ms | 2.5 ms, then 1.45 ms |
| SUSTAIN 10: attack peak over the level held | 1.00 (no overshoot) | 1.10 (overshoots 10 %) |
| SUSTAIN 5: attack peak over the level held | 1.95 (5 s note), 2.00 (8 s note) | 2.16, 2.20 |
| ATTACK 5: attack 10 to 90 % | 0.948 s | track 0.097 |
| DECAY 5 (SUSTAIN 5): to 63 % | 1.155 s (5 s note), 1.230 s (8 s note) | track 0.17 to 0.18 |
| RELEASE 5: to 63 %, time constant | 1.46 s, 1.50 s | track 0.215 |

- **The times at mark 5** are the drawn tracks at about 0.097 (attack, 2 MΩ), 0.175 (decay, 1 MΩ) and
  0.215 (release, 1 MΩ), against EG1's 0.155 for both. Different fractions for one mark on drawn A
  tapers, or C40 (6.8 uF tantalum) off its value; only the other marks can say (the next session).
- **The decay's early shape differs**: with DECAY 5 the reference leaves 90 % of its swing 352 ms after
  the attack, the circuit after 493 ms, though both reach 63 % together.
- **SUSTAIN's top.** The circuit's SUSTAIN 10 holds 9 % below its attack's peak, the reference's 2 % above
  it; SUSTAIN 5 is half of SUSTAIN 10 in both (VR31 linear, as drawn). R169 sets the top: by the owner's
  erratum 4.3 kΩ (D35). In scratch decks, 3.9 kΩ gives ratios 1.03 and 2.03, **3.6 kΩ 1.00 and 1.93**
  (SUSTAIN 10 then 2.5 % above the peak), nearest the reference's 1.00 and 1.95 (D91). The attack's threshold (R181, R176, R182)
  would do the same from the other side; the ES-6 in volts would tell which.
- **The diagnostic (D82)**: levels at each note's start as fractions of the swing, notes 1 to 7.

| Take | Reference | Circuit |
|---|---|---|
| A (0/0/0/10/0), time above 90 %, ms | 5953, 2772, 1987, 2987, 179, 92, 1987 | 5961, 2781, 1990, 2990, 184, 94, 1990 |
| B (0/0/5/5/5), level at each start | 0, 0.51, 0.54, 0.16, 0.09, 0.91, 0.14 | 0, 0.46, 0.49, 0.14, 0.07, 0.95, 0.14 |
| C (HOLD 5), level at each start | 0, 0.51, 0.60, 0.53, 0.38, 0.93, 0.42 | HOLD 0.155: 0, 0.46, 0.54, 0.47, 0.35, 0.95, 0.39 |

  The drawn EG2, isolated, repeats the reference's retriggers and HOLD: each retrigger starts from where
  the release had reached, and HOLD 5 is the hold track at about 0.155 to 0.2 (at 0.2 and above the hold
  outlasts every gap). This is the isolated bench, not the joined voice whose IC22 node failed (D68 to
  D77); it says nothing about that node's charge.

### EG1 at mark 0, measured again

With the same code on both (`compare_eg2.py`, which also reads `eg1_times 0 0`): from the gate's end the
reference's EG1 falls to 63 % in 13.4 ms, the circuit's in 13.8 ms. They differ in shape: the reference
waits 3.7 ms (the MIDI note-off's latency included) and falls with a time constant of 8.1 ms; the circuit
waits 9.3 ms and falls with 3.7 ms. The attack: 2.65 ms against 1.66 ms, both shaped as an RC charge. The
earlier "release 13.4 against 3.9 ms" set the circuit's fall from its own start against the reference's
from the gate. A resistance at the tracks' end would slow both edges; the next session's marks 0 to 2
show whether a constant is added to every mark.

### The full voice with the calibrated filters

`voice::Setup` has a `build` (D88): `Build::DRAWING`, the default, or `Build::REFERENCE_2026_11_06`, which
with `Trims::REFERENCE_2026_11_06` builds R91 and R129 at 430 kΩ and the calibrated VR7 and VR8 into the
whole voice and the block chain's groups (the pitch side stays drawn). `ms20-lab voice-netlist
[--reference]` prints the voice's default note either way; they differ in exactly those six lines
(`voice_builds_the_calibrated_filters_only_when_asked`). Saved setups without the field read as the
drawing. No full-voice note has been run with it.

### FILTER TYPE REV 2, from the takes alone

The owner asked for REV 2 next (2026-11-07): the reference offers it as a switch, and its 24 takes (even
marks) are audio evidence. **No drawing of it is in the source cache.** D3 named the later production's
filters (KLM-307, on the LM13600) as a possible second revision; the cached scan once noted as that
revision draws the Korg35 filters (corrected in `docs/circuit/sources.md`), and there is no LM13600 or
LM13700 data sheet. A transcription needs both (D93). What the takes say meanwhile (`compare_rev2.py`,
`rev2_vs_rev1.json`; PEAK 7, the peak refined between harmonics):

| Mark | LP, REV 1 | LP, REV 2 | HP, REV 1 | HP, REV 2 |
|---|---|---|---|---|
| 6 | 1519 Hz, 12.2 dB | 1194 Hz, 11.5 dB | 1305 Hz, 18.8 dB | 1025 Hz, 19.0 dB |
| 8 | 8316 Hz, 11.8 dB | 6183 Hz, 15.0 dB | 7768 Hz, 10.2 dB | 5873 Hz, 16.9 dB |
| 10 | above 19.7 kHz | 15957 Hz, 7.7 dB | above 19.7 kHz | 15458 Hz, 12.6 dB |

- REV 2 sits 417 to 513 cents (4 to 5 semitones) below REV 1 at the same mark, in both filters, and moves
  as many octaves a mark between 6 and 8 (low-pass 1423 cents a mark against 1471; high-pass 1510 against
  1544): the same CUTOFF dial and control sum, a different filter core.
- REV 2's high-pass keeps its peak at marks 8 and 10 (16.9 and 12.6 dB) where REV 1's falls (10.2 and
  3.7): REV 1's top-end loss is not shared by REV 2, so it belongs to the REV 1 filter, not the output.
- With the peak on the fundamental (mark 4) REV 2 stands higher than REV 1 (11.2 and 15.4 dB against 8.1
  and 11.1).

**The KLM-307 transcribed (D95).** With the owner's approval (D94) Korg's KLM-307 drawing and TI's LM13700
sheet are in the cache; the filters are typed as `Build::KLM307` (`docs/circuit/klm307.md`), reviewed
independently with no wiring error found, the LM13600 modelled from TI's equivalent circuit (gm 10.2 mS
and 500 uA peak output at 500 uA bias, against the sheet's 9.6 mS and 500 uA).

**Its cutoff against the takes** (`fit_rev2.py`, `fit_rev2.json`; AC, PEAK 7 peaks at marks 6 and 8, the
FCA ADJ trims swept, the cutoff sum resistor drawn and two smaller):

| Filter | Cutoff sum | Best FCA ADJ | rms | Cents a mark | Reference |
|---|---|---|---|---|---|
| Low-pass | 270K (drawn) | 0.56 | 151 cents | 1280 | 1423 |
| Low-pass | 240K | 0.48 | 54 cents | 1420 | 1423 |
| High-pass | 270K (drawn) | 0.50 | 237 cents | 1274 | 1510 |
| High-pass | 220K | 0.36 | 47 cents | 1542 | 1510 |

The drawn REV 2, like the drawn REV 1, moves about nine tenths of the reference's octaves a mark (REV 1:
1326 against 1447 low-pass). The two types sum the knob through different networks (470K into IC12 on
the early board, 270K into a 2.2K divider on the KLM-307), so a common cause (the CUTOFF pots or their
dial, which both types share on the reference) explains both with one change, where resistors would take
two (D87's 430K, and 240K or 220K here). Two marks set by hand give the slope only to about 100 cents a
mark, so this leans on, and does not settle, D87's question: the dial photographs do.

**Its resonance at the takes' drive** (`compare_rev2_drive.py`, `rev2_drive_vs_reference.json`; the drawn
cutoff sum at its best trims, the PEAK trims VR1 and VR2 swept): with the trims at their middle the peak
hardly depends on the drive (HP 6: 11.4 dB at small signal, 11.0 driven; LP 6: 10.6 and 11.2): the 10K
over 220R dividers keep the LM13600s near their linear range, and REV 2's height is set by the PEAK gain
and its diode limiters, unlike REV 1's. The reference's heights (LP 6 and 8: 11.5 and 15.0 dB; HP 6 and 8:
19.0 and 16.9) ask VR2 near 0.4 and VR1 near 0.1 to 0.35; the low-pass's shape then follows the takes
within 1.6 dB rms at LP 6, the high-pass's within 8 to 14 dB (its peaks are off frequency at the drawn
sum, and the reference's REV 2 high-pass is not explained). At VR 0 (the PEAK gain's most, 5.5) the
filters already oscillate at PEAK 7. VR1 and VR2's factory setting is not in hand, and the PEAK pot's law
is unknown for both types.

**Calibrated, provisionally (D97).** The owner set the dial's marks exactly as the panel mock-up drew them,
so a mark is a position, and a knob law cannot add octaves between marks 0 and 10: the extra range is
electrical. So REV 2 is calibrated as REV 1 was, by its cutoff sum: `Build::REFERENCE_2026_11_06_REV2`
(the KLM-307 filters, RCUT_SUM 220K high-pass and 240K low-pass, every other D87 to D90 option) with
`Trims::REFERENCE_2026_11_06` (FCA ADJ 0.360 and 0.484; VR1 0.3 and VR2 0.4). At the takes' drive
(`rev2_peak_trims_fit.json`) the peaks land on the takes' harmonics (HP 6 and 8: 1039 and 5976 Hz; LP 6
and 8: 1299 and 6236 Hz); the heights: LP 6 and 8, 11.6 and 14.5 dB (reference 11.5 and 15.0), shapes
within 4.3 and 3.1 dB rms; HP 6 and 8, 15.6 and 18.3 dB (19.0 and 16.9), shapes 10 to 13 dB rms off
(not explained). The PEAK trims rest on one PEAK mark; the next session's REV 2 PEAK takes refit them.
`ms20-lab voice-netlist --reference-rev2 [--klm307-vca]` prints the voice so built.

## How to reproduce

```
# on the Mac (numpy, scipy): the measurements
python3 scripts/calibration/reference-2026-11-06/analyze_reference.py <capture project> out
# on the Linux workstation: the circuit's sweeps (needs the filter_ac example built, CARGO_TARGET_DIR its own)
scripts/calibration/reference-2026-11-06/run_ac.sh NAME HP_CUT HP_PEAK LP_CUT LP_PEAK [VR7 VR8]
scripts/calibration/reference-2026-11-06/run_ac2.sh NAME HP_CUT HP_PEAK LP_CUT LP_PEAK VR7 VR8 R91 R129
# then, beside out/ and the fetched sweeps: compare_filters.py, fit_trims.py, fit_peaks.py,
# fit_peaks2.py, fit_peaks3.py, compare_final.py (each says what it reads)
```

The sweeps (about 3300 small CSV files) are on the lab share beside the session,
`/mnt/lab/artifacts/ms20/calibration/session-2026-11-06/circuit-sweeps/`.

The comparisons of 2026-11-07 (Linux workstation; numpy and scipy are installed there now; `analyze_reference.py`
reproduces the committed measurements to 1.5e-4 relative, the Mac's and the Linux workstation's arithmetic):

```
S=scripts/calibration/reference-2026-11-06; C=<capture project>; F=docs/calibration/reference-2026-11-06
cargo build -p ms20-lab --examples                   # CARGO_TARGET_DIR its own; the scripts default to ~/.cache/target-ms20-k2
# resonance at the drive: the drive's period, then each job of $S/jobs/drive.txt through run_drive.sh
cargo run -q -p ms20-lab --example vco1_pw -- 0 saw OUT/mix-saw.csv > OUT/mix-saw.cir
scripts/ngspice.sh -b OUT/mix-saw.cir
python3 $S/drive_period.py OUT/mix-saw.csv 259.8415 RUNS/period.txt
xargs -P4 -L1 $S/run_drive.sh RUNS < $S/jobs/drive.txt
python3 $S/compare_drive.py RUNS $F/filters.json $F/drive_vs_reference.json
# VCO 2: vco2_wave saw|square|pulse into RUNS/{saw,square,pulse}.csv, then
python3 $S/compare_vco2.py RUNS $F/oscillators.json $F/vco2_vs_circuit.json
# EG2: xargs -P4 -L1 $S/run_eg2.sh RUNS < $S/jobs/eg2.txt (and jobs/eg2-diag.txt); eg1_times 0 0 for EG1 at mark 0
python3 $S/compare_eg2.py $C RUNS EG1_RUN.csv $F/eg2_vs_circuit.json
python3 $S/compare_eg2_diag.py RUNS $F/eg2.json $F/eg2_diag_vs_circuit.json
```

Every run of 2026-11-07 (decks, logs, gzipped CSVs, the job lists) is on the share in
`circuit-sweeps/2026-11-07-lab-linux/`, with the scratch decks for D89 and D91 marked as such.

## The next session

Planned in `reference-session-2-plan.md` (stage list `scripts/calibration/reference-session-2/stages.py`),
waiting for the owner's OK (D92, D94): PEAK at every mark at two levels and without input, LEVEL at every
mark, each CUTOFF mark by self-oscillation with photographs of the dials, PW at every mark, every EG1 and
EG2 time knob at every mark, the low-pass's floor with and without input, the high-pass's top end at two
levels, the takes that looked misset and REV 2's PEAK and dial; 220 takes, about 2 h 35 min, in two tiers.
Deferred about ten days (D94). PITCH and MASTER TUNE are left for later.
