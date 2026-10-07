# Brief: the MS-20's voice in SPICE

Written 2026-10-06 by the project's lead for the lead and its workers. This brief is the frozen
baseline: don't edit it. Record every decision, deviation and open question in
`docs/decisions.md` (dated, with the reason, and whether the owner approved it); where they
conflict, `decisions.md` wins.

## The goal

Build the ground truth for a circuit-derived MS-20 plug-in: a faithful SPICE transcription of
the Korg MS-20's voice, taken from its service manual and simulated in ngspice 47, and a
checked-in set of reference notes. Later work will model the voice in real time and score it
against these notes, so the transcription has to be right, traceable to the drawings, and
reproducible bit for bit.

The real-time model, the plug-in, its panel and its name are later stages, each with its own
brief once this one is done.

## How the work is run

A Claude lead keeps the plan, this brief, `docs/decisions.md`, `docs/work/STATUS.md`, every
review and every merge, and everything said to the owner. Codex workers (GPT-6.1 Sol, extra
high reasoning) do bounded tasks, each with its own brief in `docs/work/<task>.md`, its own
branch `w/<task>` and its own worktree beside the checkout. At most two workers run at once, and
at most one of them simulates heavily. The lead looks at each worker at least once an hour and
stops and re-briefs any that stalls. The lead reviews and merges every branch; the transcription
and the reference also get reviews with fresh context.

## Where this starts

An earlier agent worked on the MS-20 from 2026-09-30 to 2026-10-05 and produced no reference.
It powered the whole voice from the 120 V mains through the transformer and never got past
4 ms of audio, tightened tolerances as runs failed, and ran about 40 one-off experiments. Its
work is kept as an archive in `~/Code/ms20-reference` (`docs/ms20/`, `crates/daw-ms20-lab/`,
the DMS20 section of `docs/DECISIONS.md`). Leave that repository untouched: never commit or
push there (its `origin` is the owner's DAW-v3 checkout).

Worth keeping from it, once each piece is checked against its reviewers' reports
(`docs/ms20/review*.md`, `verification.md`, `handoff.md`, `HANDOVER.md`): the sources and their
manifest, the transcription, `components.md`, `assumptions.md` and the per-block netlist
builders (`crates/daw-ms20-lab/src/*.rs`, not `src/bin/`). Its handover trusts the KLM-127 OLD
PRODUCTION with its Korg35 filters, the KLM-128 and the KLM-129 transcriptions. Bring a piece
over only when it checks out, rewritten into this repository's shape and plain prose. Leave
behind the experiments, the probe binaries, the DAW wrappers and the old decisions section.

## The precedent to follow

The TR-808 (`~/Code/808-circuit`) finished its reference in about 7.5 hours. Read its
`docs/brief.md` and `docs/decisions.md` first, and copy its shape.

| What | Where in `~/Code/808-circuit` |
|---|---|
| Sources and their hash manifest | `docs/circuit/sources.md`, `docs/circuit/sources/manifest.tsv`, `scripts/fetch-sources.sh` |
| The unit and revision modelled | `docs/circuit/manifest.md` |
| Transcription by block, with errata | `docs/circuit/*.md` (for example `bd.md`, `shared.md`) |
| The transcription as data | `crates/tr808-circuit/src/{circuit,part,panel,devices}.rs` |
| Netlists, runs, reference, checks | `crates/tr808-lab/src/{netlist,models,hit,reference,checks,calibrate}.rs` |
| Device models from data sheets | `docs/circuit/components.md`, `crates/tr808-circuit/src/devices.rs` |
| Numbered assumptions | `docs/circuit/assumptions.md` |
| Convergence study | `docs/circuit/reference.md`, "Convergence"; its D21 |
| Calibration on the circuit | `docs/circuit/calibration.md`; its D14 |
| Reference set and hashes | `docs/circuit/reference.md`, `reference/`, `reference.tsv`, `scripts/regen-reference.sh` |
| Independent review | `docs/circuit/review-transcription.md` |
| Recordings of real units | `docs/circuit/recordings.md`; its D23 to D31 |

The SY-1's lab (`~/Code/mc-79/docs/circuit/`, start at `README.md`) is the earlier precedent.
You may copy and adapt code from both (the owner's, GPL-3.0-or-later). The ngspice runner is
`plugin-kit-spice` from `github.com/idlefoundry/plugin-kit`, pinned by commit in `Cargo.toml`;
a fix to it is made in the kit, never here.

## The unit modelled

The early production, as `docs/circuit/manifest.md` fixes it: the KLM-127 OLD PRODUCTION main
board with its two Korg35 filter chips (their internals from Korg's letter of 5 December 2000,
drawn by Yasuhiko Mori), the KLM-128 auxiliary board and the KLM-129 external signal processor,
from the service manual cached as `Korg_MS-20_Service_Manual.pdf`. The later production (the
KLM-127 NEW PRODUCTION with the KLM-307 filter board on the LM13600) is not mixed in; it may
come later as a second revision.

## Scope

**The reference voice** is what plays with no cables patched, with the panel's normals as
wired: the keyboard's pitch voltage, trigger and portamento; VCO1 and VCO2 with their waveform
selectors and the ring modulator; the mixer; the high-pass and low-pass filters; the VCA and the
main output; EG1, EG2, the modulation generator, the wheel and the total modulation.

**The KLM-128 patch-panel modules** (noise, sample-and-hold, the modulation VCA) are
transcribed and covered by a few documented patches from the owner's manual.

**Blocks checked on their own, not in the voice:**
- the power supply: transcribed, and run as a block to show its outputs against the voice's
  load;
- the external signal processor (KLM-129): transcribed and run as a block; it joins the
  reference when the plug-in has an audio input.

**The rails:** the voice runs from ideal +15 V and -15 V sources, the documented voltages.
Never put the supply in the voice's reference.

**Out of scope:** the headphone amplifier, anything after the main output, the cabinet wiring
beyond the normals. The key contacts are ideal switches.

If something can't be classified, decide, record it in `decisions.md`, and move on.

## Rules

These are the owner's standing rules.

- **Sources:**
  - Free public documents only (service manuals, owner's manuals, data sheets, photographs), up
    to 500 MB in total. No accounts, payments or executables.
  - Commit only the manifest of URLs and SHA-256s and a fetch script that checks them and exits
    non-zero on any failure. The cache is `~/.cache/ms20-sources`, filled first from the
    archive's `~/.cache/daw-ms20-sources` with every hash checked.
  - Korg's Korg35 letter states a personal, educational-use condition: keep the scan in the
    private cache, never re-host it, and transcribe the circuit in our own words. This is
    revisited before any release.
  - Ask the owner before each new download, with its file, source, size and SHA-256.
- **Recordings of real units:** allowed and wanted, to check the transcription and decide open
  questions. Original MS-20s only, never the MS-20 mini, the kit, clones, emulations or
  installed software; free files only, each one approved by the owner before it is downloaded,
  its SHA-256 recorded, kept out of git under `~/.cache/ms20-sources/recordings`. Compare
  pitch, envelope timing, filter frequency and resonance, never level. Say which production a
  recording comes from where it is known.
- **Don't read** `~/Code/DAW-v2`, `~/Code/daw-scratch` or `~/Code/daw-corpus-*`. Don't disassemble
  or inspect installed software.
- **Device models:** from data sheets, each with its provenance and a confidence rating
  (documented, data-sheet derived, inferred, generic, fitted, unknown), each tested against the
  data-sheet figures it claims before anything long is rendered. No vendor or third-party SPICE
  model copied. Where `~/Code/mc-79` or `~/Code/808-circuit` has a data-sheet model of the same
  part, reuse it, cited.
- **Values:** read from the best scan in zoomed crops (at most about 1000 x 800 pixels) and
  cross-check each against the parts list. Never give a pot a taper the drawings don't state.
  Never change a drawn value without recording it as an erratum (with evidence) or a deviation
  (with the owner's approval).
- **The machines are shared** (`AGENTS.md`):
  - Sessions on omarchy start at nice -8, so `nice -n 19` reaches only 11. Workers are started
    at nice 19 (`nice -n 27`), and everything they start inherits it.
  - ngspice only through `plugin-kit-spice` or `scripts/ngspice.sh`: four slots for the whole
    machine, the timing lock held shared. Builds with `CARGO_BUILD_JOBS=4`, under
    `ionice -c3`.
  - Kill only your own processes, by exact PID, after reading the command line. Never
    `pkill -f`. No system settings.
  - Long runs may go to the Windows machine (ngspice 47 at `C:\Spice64`) or the Mac (Homebrew's
    ngspice 47) when omarchy is busy; check each is idle first. Record the machine that made
    every file: results differ between builds in their last bits, so a file is regenerated on
    the machine that made it.
- **No fixed time-chunking and no fixed pauses.** The earlier brief's "2-minute chunks" and its
  recovery-only writing are withdrawn. Run a simulation as long as it needs; the slots and the
  lock do the sharing. Write as you go, plainly.
- **Git:** this repository, `~/Code/ms20-circuit`, with a private remote
  `github.com/idlefoundry/ms20-circuit`. Workers commit on their own branch and never push or
  merge; the lead merges into `main` and pushes `main` and its branches. Small commits; the
  lead's end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. `.gitattributes`
  keeps text LF.
- **Trademarks:** "Korg" and "MS-20" may appear in these documents as facts about the instrument
  modelled. Nothing here names a product.
- **Writing:** whole sentences, no run-together numbers or abbreviations, no invented acronyms.
  `decisions.md` holds decisions only; experiments go in workers' reports.

## What to deliver

1. **Sources** (`docs/circuit/sources.md`, `sources/manifest.tsv`, `scripts/fetch-sources.sh`),
   each tagged P (Korg's own), D (data sheet), T (third party) or W (web context).
2. **`docs/circuit/manifest.md`:** the revision modelled, a drawing for every block, the
   production changes known and which is modelled.
3. **A transcription per block** (`docs/circuit/<block>.md`): every part with its designator,
   value and the node on every terminal; how the block works; errata with their evidence;
   discrepancies between sources and how each was resolved. Counts per section are checked
   against the parts list, each difference explained.
4. **The transcription as data** (`crates/ms20-circuit`), which generates the netlists
   (`crates/ms20-lab`) and the parts tables in the docs; a test checks each netlist against its
   table part for part. Each block can be simulated on its own; the voice is the blocks joined
   as wired.
5. **`components.md`** and the device models, each tested against its data sheet's figures.
6. **`assumptions.md`**, numbered A1 onward, each with when to revisit it: the ideal rails, the
   key contacts, temperature, the noise source and its seed, the Korg35's unknown device
   parameters, and every part not modelled.
7. **The whole voice through ngspice on day one:** the voice assembled, one note run from a
   settled operating point, and its cost measured (CPU seconds per second of audio, on which
   machine) in `docs/circuit/timing.md`. Size the reference set from that timing.
8. **The power supply as a block** (`docs/circuit/power.md`): its regulators' outputs under the
   voice's load, against the +15 V and -15 V the voice assumes.
9. **A convergence study** (`docs/circuit/convergence.md`): solver settings chosen as the
   loosest that stay within target of a tighter setting (for example pitch within 1 cent, the
   residual at most -70 dB, as the TR-808's D21), then proved by running again at half the time
   step. Never answer non-convergence by tightening tolerances.
10. **Calibration** (`docs/circuit/calibration.md`): the service manual's adjustment procedures
    (pages 12 and 13 of the scan) run on the circuit; the trimmer positions kept as constants
    that a test derives again.
11. **Checks against the manual's own figures** (`docs/circuit/checks.md`): every figure the
    manual gives (adjustments, ranges, specifications), measured and tabulated beside it, each
    miss explained as a transcription error, a model limit or a documented spread.
12. **The independent review of the transcription, before any long render**
    (`docs/circuit/review-transcription.md`), by an agent of the other vendor with fresh
    context, given only the sources, the transcription and the netlists, at a commit. Its
    findings fixed or recorded.
13. **A preview the owner can hear** (`docs/circuit/preview.md` and its WAVs): the reference
    set's notes at the convergence study's fast setting, DC removed, with a table of what each
    one is. The owner listens before the precise run starts.
14. **The reference set** (`docs/circuit/reference.md`, `reference/`, `reference.tsv`,
    `scripts/regen-reference.sh`): 96 kHz 32-bit float WAVs (1.0 = 1 V at the main output) and
    a JSON per note with its settings, the ngspice version, the options and the machine. Each
    note starts from a settled operating point and runs at least 1 s, or until its release has
    fallen 60 dB. Coverage: the documented default patch; each control at its minimum, middle
    and maximum one at a time around it; every switch position; the owner's manual's patches
    (at least 10); notes across the keyboard; the patch-panel modules' patches. Regeneration
    from a named commit reproduces every hash. Keep the total under about 100 MB, and say how.
15. **The second review** (`docs/circuit/review-reference.md`): a fresh agent given the sources,
    the transcription and the results checks the chain from drawing to audio.
16. **Comparison with recordings of real units** (`docs/circuit/recordings.md`), measured with
    the same code that measures the reference.
17. **Tests** (`cargo test`): the netlists against the parts tables; the device models against
    their data sheets; a short simulation of each block and of the voice that must converge; the
    reference hashes, with a subset regenerated bit for bit. ngspice results cached by the
    netlist's hash in a directory an environment variable names. Tests needing ngspice skip
    without it unless `REQUIRE_NGSPICE` is set. Every check fails on NaN, short input or a
    missing tool.

## Pitfalls already met

- **The supply in the voice.** The archive's voice ran from the mains through the transformer
  and never passed 4 ms. Ideal rails; the supply on its own.
- **Tightening tolerances.** The archive ran at reltol 1e-6, abstol 1e-12, chgtol 1e-14 and
  still failed. A failure that moves from part to part means a shared model or the set-up is
  wrong: find it. Settings come only from the convergence study.
- **Diagnostics instead of progress.** About 40 one-off experiments and a 17,500-line probe
  program, with no reference. Every experiment answers a question on the way to "Done when", and
  the stuck rule ends a run of them.
- **Cold starts.** Start each note from a settled operating point (an operating-point analysis,
  then at least 1 ms of settling, longer where a time constant needs it, recorded). Don't
  simulate power-on. The ARP 2600 agent lost days simulating its keyboard's start-up.
- **Time-chunking.** Cutting 1 s runs into 120 ms pieces to obey a "2-minute" rule. Run it whole.
- **Unreadable records.** A 4,400-line decisions section in run-together prose, and about
  35,700 lines left uncommitted. Commit often; keep the records short.
- **From the TR-808 and the SY-1:** noise as an inline piecewise-linear source, not
  `filesource`; ideal switches ramped over about 10 us; never name a subcircuit port `gnd`;
  every simulation in its own work directory; a fetch script that exits non-zero on failure;
  listening files with their DC removed and their tails not cut short.
- **From the CA-72:** values misread from the scan (2.2K read as 22K) and an invented pot taper.
  Cross-check every value against the parts list; take tapers only from the drawings.
- **Gates that pass on what they can't measure:** NaN dropped by `f64::max`, a short render
  truncated by `zip`. Every check fails on NaN and short input.

## When to stop and ask

- A decision that is the owner's: a drawn value changed by deviation (for example R169, printed
  43K, where the manual's 0 to 5 V sustain figure suggests 4.3k); a new download; anything
  public; the first run of a new kind on another machine; removing repositories, branches or
  folders the lead did not make.
- No usable source at all, or a forbidden action needed.
- **Stuck:** three experiments in a row end without an identified cause, or one working day
  passes with no progress towards "Done when" (here: no reference audio yet). Stop, and report
  the blocker with options and a recommendation. Don't open another diagnostic.

## Done when

- Every in-scope part on the drawings is in the transcription; counts per section are checked
  against the parts list, and each difference is explained. (`docs/circuit/*.md`, the parts
  test)
- The device models meet their data sheets' figures. (`components.md`, the device tests)
- The supply is checked as a block. (`power.md`)
- The convergence study chose the settings, proved at half the step. (`convergence.md`)
- The manual's adjustments run on the circuit, and its figures are tabulated with every miss
  explained. (`calibration.md`, `checks.md`)
- The independent transcription review came before the long render, and its findings are fixed
  or recorded. (`review-transcription.md`)
- The owner has heard the preview. (`preview.md`, `decisions.md`)
- Every reference note simulates without an error, and regeneration reproduces the checked-in
  hashes. (`reference.md`, `reference.tsv`, the hash test)
- The second review is done. (`review-reference.md`)
- The reference is compared with recordings of real units. (`recordings.md`)
- `cargo test`, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass.
- `README.md` indexes the documents and states the limitations and open questions.

At each milestone the lead reports to the owner in a few lines: what is accepted, what is
running, what is next, and any question that is theirs.
