# Task: round 2's knob laws on `REFERENCE_2026_11_23` (worker brief)

Branch `w/reference-2026-11-23-build`, worktree `~/Code/ms20-circuit-w-reference-2026-11-23-build` on the Linux workstation. This
continues the build task (`docs/work/reference-2026-11-23-build.md` and its report), which finished at ae588da.
The lead merges; you never push or merge.

## Goal

Extend `REFERENCE_2026_11_23` with the knob laws and behaviour that the hardware session's round 2 measured. The
owner's decision 1 (measured laws on every knob, including round 2's) covers this. Use the mechanism the build task
made: `Tapers::Reference20261123`, `part::MeasuredLaw` and the fit benches. Read the build report first. Its
lessons apply here too:

- EG2 simulations need a maximum step of 100 µs or less.
- A taper can't scale a time.
- A mark beyond the drawn parts' reach is recorded, not forced.

## The measurements (committed beside the round-1 ones)

- `docs/calibration/reference-2026-11-23/round2-oscillators.md` and `round2-oscillators-results.json`, whose
  top-level "laws" object is machine-readable.
- `docs/calibration/reference-2026-11-23/round2-filters.md` and `round2-filters-results.json`, with the same
  "laws" object.
- The `round2-*.png` figures.

## In scope

1. **FM EG1 and FM MG depth tapers.** The two share one taper, the LEVEL pot's two-slope shape scaled to about
   0.7. The takes measure them at marks 1, 2, 4, 6, 8 and 10, in cents per volt.
   - FM EG1 is zero at EG1's full level (about 4.88 V) and lowers the pitch below it: it acts as EG1 REV with a
     negative depth.
   - First establish whether the drawn circuit already routes it that way. If it does, only the taper changes. If
     it doesn't, that's a finding for the lead and owner; stop that part and write it up.
2. **Filter EG2 and MG depth tapers** (all four pots). These are measured at marks 2, 4, 6, 8 and 10, in octaves
   per volt, and LP and HP agree.
   - EG2's cutoff modulation is zero at full EG2 (about 5.0 V) and pulls the cutoff down below it: −k × EG2 REV.
   - Check the drawn circuit for this the same way. Treat it as the key question of this task, since a model that
     adds EG2 upward would be up to 9 octaves wrong.
3. **The FM switch.** ON removes the MG from both VCOs and frequency-modulates VCO 2 by VCO 1's saw at audio rate,
   through the FM MG pot (2720–2930 cents peak to peak at FM MG 6).
   - Check what the drawn circuit does. The K-2 MK II may differ from the MS-20 here.
   - Model it on the reference build only if the circuit supports it. Otherwise write it up.
4. **PWM IN with the jack in.** The PW pot becomes a depth (3.19 to 19.87 duty points per volt at PW 2 to 10,
   about 2.0 a mark). 0 V gives a square. The static PW law equals PWM IN normalled to about +2.75 V.
   - The drawing has no PWM jack (a K-2 departure, noted in round 1). Propose how the reference build would carry
     it, and implement it only if it fits the build's existing structure cleanly.
5. **VCO 2 PITCH taper:** about 614 cents a mark from 1 to 9, 181 and 205 cents at the end steps, a range of −26.3
   to +27.7 semitones at MIDI 60. Hand-setting puts tens of cents on each mark, so state your tolerance.
6. **REV 2 high-pass.**
   - Fit the CUTOFF taper from its self-oscillation table, as the build did for REV 2 LP.
   - Fit the REV 2 PEAK tapers for HP and LP at CUTOFF 6 from the PEAK-law tables.
   - Note the mark-9 coincidence with REV 2 LP (0.07 cent) and the mark-6 outlier the analysis reports.
7. **The two limits the build report left as follow-ups, where they need no new part.**
   - The large-signal limiter against the 2 V p-p compression: REV 1 and REV 2 at PEAK 7, from round 1's and round
     2's sweep takes.
   - Round 2's HOLD law at marks 9 and 10 (14.27 s and 15.42 s), against the shared EG law.

## Out of scope

These are waiting for owner answers, so don't change them:

- the VCA choice;
- per-control parts that scale EG times;
- PORTAMENTO's C6;
- refitting R169;
- R69's series value. Keep 19.8 kΩ.

Also out of scope: the real-time models, the plug-in, `docs/decisions.md`, `docs/work/STATUS.md` and previews.

## Limits, checks and stopping

As in `docs/work/reference-2026-11-23-build.md`: the shared-machine rules is binding (nice 19 under ionice, CARGO_BUILD_JOBS=4,
ngspice only through the slots, kill only your own PIDs, never push or merge, no downloads, off-limits folders).

- the Linux workstation's /home has about 70 GB free, so keep your target directory and scratch small and delete them at the end.
- The existing load guard ("load must be below 24") fails some tests when Linux workstation is busy. Rerun those alone when
  the load allows, and report which.
- Add tests that pin each new fit and show one failing on a deliberately broken fit. The drawing and 2026-11-06
  builds' netlists must stay byte-identical.
- Stuck rule: three experiments in a row with no identified cause, or two hours on one failure, means stop that
  part and write it up.

## Deliver

Append a "Round 2" part to `docs/work/reference-2026-11-23-build-report.md`, in the same per-item format:

- what changed;
- the ngspice fit at each measured mark, with residuals;
- the tests that pin it;
- what wasn't done, and why;
- the questions for the owner or lead. Put the drawn-circuit findings for items 1–3 first.

Finish with the commit hash, the exact check commands and their results, and the machines used.
