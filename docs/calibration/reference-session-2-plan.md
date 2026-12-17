# The second session at the hardware reference: the plan

**Status: proposed; the session is deferred about ten days (D94). Nothing is recorded before the
owner's OK.** Written
2026-11-07 from the session of 2026-11-06 (`reference-2026-11-06.md`) and its comparisons with the
circuit. The stage list is code: `scripts/calibration/reference-session-2/stages.py` (run it for
the list and the time of each block).

## How it runs

As the first session (D85): the Mac at the reference, the same rig and wiring, the same home panel.
For each take the staging script (`k2stage.py`) shows the panel mock-up with the controls that
moved since the last take ringed in red; the owner sets them, photographs the panel and types "go".
No knob turns during a take. Filter, level and waveform takes are the first session's 5 s clip
(FMARK: MIDI 60 from 1 s to 4 s).

**Before the session (worker, on the Mac, after the OK):**
1. Three new MIDI clips in the capture project, at MIDI 60 as the others: EGT (20 s; a note from
   1 s to 9 s), EGL (60 s; a note from 1 s to 31 s), EGH (30 s; a 0.1 s note at 1 s). `capture.py`
   finds clips by name in `capture-setup.json`, so each is one entry there.
2. The staging script imports `STAGES` and `MODES` from `stages.py` and its menu-letter table gains
   the three modes; `k2stage.py list` and `show` then work as before. Check every stage's picture
   renders before the owner sits down.
3. Copy the first session's `last-panel.json` aside, so the first picture rings the changes from
   home.

**Photographs, without audio** (about 5 minutes, any time): each of LP CUTOFF, HP CUTOFF, LP PEAK,
HP PEAK, PW, the three EG1 and five EG2 time knobs at both stops and at mark 5, square on and close,
with the printed scale in view. These say whether marks 0 and 10 sit at the stops, which separates
a dial printed over more travel from R91 and R129 (D86, D87) and from a steeper pot law.

## The blocks, in order

| Block | Takes | What it settles |
|---|---|---|
| check | 1 | the open take again: the rig and the unit as on 2026-11-06 |
| peak | 71 | PEAK's law against the filter's saturation (below) |
| cutoff | 22 | each CUTOFF mark by the filter's own oscillation, nothing driving it |
| rev2 | 22 | FILTER TYPE REV 2: PEAK at every mark and each LP CUTOFF mark self-oscillating (tier 2) |
| pw | 11 | VCO 1's PW at every mark |
| eg | 67 | every EG1 and EG2 time knob at every mark; SUSTAIN's law; EG1 at 0 again |
| leak | 5 | the floor with the low-pass shut, and where it comes from |
| hp-top | 11 | the high-pass losing its top from mark 7, at two levels |
| retake | 10 | the takes that looked misset |
| **total** | **220** | **about 2 h 35 min** at 30 s to set a take; tier 1 only: 159 takes, 1 h 49 min |

Tier 2 (61 takes: REV 2, EG2 SUSTAIN, HOLD, EG1 DELAY and the LEVEL 2 retakes at PEAK 7) can go to
another evening. The blocks are independent: the session can stop after any block.

### peak (71 takes)

The comparison of 2026-11-07 ("Resonance at the takes' drive" in the report) found the gap at
PEAK 7 explained by the filter's saturation at the drawn drive, or by a smaller small-signal
resonance (a PEAK law), or by both: one level cannot tell. These takes can.

- LP CUTOFF 7, PEAK every mark at VCO 1 LEVEL 5 and then 2, and PEAK 6 to 10 at LEVEL 0 (27). A
  pot law changes the height at every level alike; saturation lowers it more at the higher level.
  In the circuit the two levels differ most at PEAK 5 to 7 (7.5 dB at PEAK 7, if the LEVEL pot were
  linear), hardly below 4, and from PEAK 8 the filter oscillates or locks to the note. At LEVEL 0
  the filter is not driven: the mark where it starts to oscillate on its own (the drawn circuit's
  is between 7 and 8), and its pitch, are the PEAK law's most direct reading; below the onset the
  output is silent, so marks 0 to 5 are not taken.
- VCO 1 LEVEL every mark at LP 7, PEAK 7 (11): the peak's height against the level, the
  saturation curve itself, which with the circuit's gives the drive in volts the first session
  lacked.
- VCO 1 LEVEL every mark with the filters open (11): the LEVEL pot's law (VR13 is drawn A taper),
  so that the levels above can be put on the circuit's scale.
- HP CUTOFF 6, PEAK every mark at LEVEL 5 and 2 (22): the same for the high-pass.

### cutoff (22 takes)

LP CUTOFF every mark at PEAK 10 and VCO 1 LEVEL 0, then HP CUTOFF every mark the same. The filter's
own pitch is its cutoff, with no harmonic grid to interpolate on and no drive. With the
photographs, it gives each dial's law from mark 0 to 10, which the PEAK 7 takes resolve only from
about mark 4 to 9.

### rev2 (22 takes, tier 2)

FILTER TYPE REV 2, now transcribed (D95): LP CUTOFF 7 with PEAK at every mark at LEVEL 5, then LP
CUTOFF at every mark with PEAK 10 and VCO 1 LEVEL 0. REV 2's resonance hardly depends on the level in
the circuit, so one level is enough; these fit its PEAK trims VR1 and VR2 (whose factory setting is not
in hand) and its dial, which bears on D96.

### pw (11 takes)

VCO 1 PULSE, PW every mark. The first session had one setting (straight up), which matched the
circuit's travel 0.43 to 0.45; this gives the law.

### eg (67 takes)

Each from home with one knob of each envelope moved, both envelopes read on the ES-6 in the same
take: EG1 ATTACK with EG2 ATTACK, and EG1 RELEASE with EG2 RELEASE, at every mark (22); EG2 DECAY
at every mark with SUSTAIN 0, so the decay falls all the way (11); EG2 SUSTAIN at every mark, its
level law (11, tier 2); EG2 HOLD at every mark under a 0.1 s note (11, tier 2); EG1 DELAY at every
mark (11, tier 2); and the all-zero take again at the end (1), against the first take of the block.
Marks 0 to 6 use the 20 s clip, 7 to 10 the 60 s one (the drawn tracks at full travel give attacks
of about 10 to 13 s).

**EG1 at mark 0.** Measured again with one code for both (report, "EG1 at mark 0"), the reference's
release at 0 is not slower than the circuit's: 13.4 against 13.8 ms to 63 %. Its shape differs (a
3.7 ms delay and an 8.1 ms fall against the circuit's 9.3 ms and 3.7 ms), and its attack is slower
(2.65 against 1.66 ms). Marks 0, 1 and 2 of the new takes give each track's time where it starts:
a resistance at the track's end (a pot's minimum, or a series part) adds a constant to every mark,
which a law does not. No extra take is needed beyond the block's.

### leak (5 takes)

LP CUTOFF 2, 1 and 0 again (3); LP 0 with VCO 1 LEVEL 0 (1): if the -40 dB floor stays, the signal
reaches the output by another way than the mixer; LP 0 with the main audio input unplugged at the
interface, during the take (1): the recording chain's own floor and crosstalk from the other
inputs, while the note plays.

### hp-top (11 takes)

HP CUTOFF 6 to 10 at PEAK 0 at LEVEL 5 again (5), then at LEVEL 2 (5), with the open take at LEVEL
2 (1). The loss of 5 to 10 dB above 8 kHz from HP 7 is not in the circuit at small signal or at the
drawn drive; a loss that changes with the level is the stage saturating, one that does not is a
part.

### retake (10 takes)

HP 4 at PEAK 0 in FILTER TYPE REV 1 and REV 2, with the REV 2 open take (3); LP 10 at PEAK 0 as a
5 s take (1); LP and HP 3 to 5 at PEAK 7 at LEVEL 2 (6, tier 2), where the peak sits on the
fundamental and the first session's takes were compressed throughout.

## Questions for the owner (D92)

1. **Go ahead with this plan?** (a) as written, both tiers in one session; (b) tier 1 now, tier 2
   another evening; (c) changes first. Recommendation: (b).
2. **"Audio input unplugged"** is read here as the main audio cable out of the interface's input
   1 during a take with the low-pass shut. If you meant the reference's own input (a dummy plug in a
   filter or external-signal jack), say which jack and I will add that take.
3. **A voltmeter**, if one is at hand: EG2 OUT held at SUSTAIN 10 during one EGL take, read in volts,
   calibrates the ES-6 and so the envelopes' levels (today ratios only). Optional; one reading.
