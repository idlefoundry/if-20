# The hardware reference, session of 2026-11-06

What the owner's hardware reference (D79, D80) recorded on the evening of 2026-11-06, what it says, and
how its filters compare with the drawn circuit in ngspice. Written by a Claude agent overnight on the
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

**The circuit** (`crates/ms20-lab/examples/filter_ac.rs`, ngspice 47 on omarchy). The isolated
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
  circuit's small-signal peak 21 to 25 dB. Part of this is the reference's filter saturating under a
  full saw (its peak harmonic was as loud as the whole open note), which an AC sweep does not see;
  part may be the PEAK pot's law (only marks 0 and 7 were taken). A transient render at the take's
  drive, and PEAK at more marks, are needed before any change.
- **The floor with the low-pass shut.** At LP marks 0 to 2 the reference's response flattens at about
  40 dB below the open note at every harmonic; the drawn circuit keeps falling (55 dB and more). Signal
  reaches the reference's output around the filter (its own feedthrough, or the board's). Not
  investigated.
- **The high-pass's top end.** From HP mark 7 up, the reference's response falls 5 to 10 dB above
  8 kHz relative to its open take, which the circuit does not do; this also pulls a fit of the PEAK 0
  shapes towards a higher VR7 (0.65) than the resonant peaks support. Not explained.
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
- At mark 0 the reference is slower than the drawn circuit's end of track: attack 2.6 against 1.8 ms,
  release 13.4 against 3.9 ms. A resistance in series with the tracks, or the release path's
  minimum, on the reference; not investigated.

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

## How to reproduce

```
# on the Mac (numpy, scipy): the measurements
python3 scripts/calibration/reference-2026-11-06/analyze_reference.py <capture project> out
# on omarchy: the circuit's sweeps (needs the filter_ac example built, CARGO_TARGET_DIR its own)
scripts/calibration/reference-2026-11-06/run_ac.sh NAME HP_CUT HP_PEAK LP_CUT LP_PEAK [VR7 VR8]
scripts/calibration/reference-2026-11-06/run_ac2.sh NAME HP_CUT HP_PEAK LP_CUT LP_PEAK VR7 VR8 R91 R129
# then, beside out/ and the fetched sweeps: compare_filters.py, fit_trims.py, fit_peaks.py,
# fit_peaks2.py, fit_peaks3.py, compare_final.py (each says what it reads)
```

The sweeps (about 3300 small CSV files) are on the lab share beside the session,
`/mnt/lab/artifacts/ms20/calibration/session-2026-11-06/circuit-sweeps/`.

## The next session

What these takes cannot settle, in the order it would pay off:

1. **The CUTOFF knobs' dials**: a photograph of each knob at every printed mark (square on), so a
   steeper dial can be told from R129 and R91 (D86).
2. **PEAK at every mark** for both filters, at two cutoffs, and the same takes at a lower mixer level
   (VCO 1 LEVEL 2), to separate the PEAK pot's law from the filter's saturation.
3. **EG1 and EG2 times at every mark** (attack, decay, release, hold), each alone from home: the laws
   of VR27 to VR29 and EG2's tracks, of which only marks 0 and 5 are known.
4. **PW at its printed positions** and the oscillators' PITCH and MASTER TUNE at their marks.
5. The low-pass shut with VCO 1 LEVEL at 0 (the floor's source: the filter, or the board around it).

Each can use the same staged takes (`k2stage.py`), the 5 s filter clip, and one picture per stage.
