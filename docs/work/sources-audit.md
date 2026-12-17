# Worker brief: the sources, the revision, and what of the archive checks out

Written 2026-10-06 by the lead for one worker. Read the shared-machine rules and `docs/brief.md` first;
they hold the project's rules, and this brief adds to them.

## The task and why

This project restarts the Korg MS-20's SPICE reference. An earlier attempt's work is archived,
read-only, in `~/Code/ms20-reference` (its `docs/ms20/` and `crates/daw-ms20-lab/src/`). Before
anything from it is built on, three things are needed:

1. **The sources**, in this repository's shape: the cache `~/.cache/ms20-sources` filled from
   the archive's cache `~/.cache/daw-ms20-sources` (copy, never move; every SHA-256 checked),
   `docs/circuit/sources/manifest.tsv`, `docs/circuit/sources.md` and
   `scripts/fetch-sources.sh`. Copy the shape of `<tr808-lab>`'s files of the same names.
   - Keep only the sources this project uses: the service manuals, the owner's manual, Korg's
     Korg35 letter, the Stinchcombe study, the data sheets, the wiring photograph and the
     ngspice manual. Leave out what only served the archive's experiments (the Cargo pages,
     ngspice's C sources, the lecture notes, `*.received` and `*.source.json` files), and list
     each one left out with a word of why in `sources.md`.
   - Tag each source P (Korg's own), D (data sheet), T (third party) or W (web context), with
     its use in one plain sentence.
   - The fetch script fills the cache from each URL only for a file that is missing, checks
     every hash, and exits non-zero on any failure (a missing file it can't fetch, a hash that
     doesn't match). **Don't let it download anything in this task**: every file is already
     cached. Show it fails by running it against a scratch copy of the cache with one file
     altered (in a temporary directory, never in either real cache), through an environment
     variable that names the cache.
2. **`docs/circuit/manifest.md`**, rewritten in plain prose from the archive's
   `docs/ms20/manifest.md`: the revision modelled (KLM-127 OLD PRODUCTION with its Korg35
   filters, KLM-128 and KLM-129, decided in `docs/decisions.md` D3), the drawing and PDF page
   for every block, and the known production changes (the KLM-127 NEW PRODUCTION and the
   KLM-307 filter board) with which is modelled. Confirm each page's title block yourself from
   the scan (render pages with `pdftoppm` into a scratch directory; read crops of at most about
   1000 x 800 pixels).
3. **`docs/circuit/carryover.md`**: for each block of the archive's transcription, whether it
   can be carried over. The blocks: keyboard pitch voltage, trigger and portamento; VCO1; VCO2;
   the ring modulator; the waveform selectors and mixer; the Korg35 internals; the high-pass
   filter; the low-pass filter; the VCA and main output; EG1; EG2; the modulation generator;
   the wheel and total modulation; noise; sample-and-hold; the modulation VCA; the external
   signal processor; the power supply. For each:
   - where it is in the archive (`docs/ms20/transcription.md` sections, the builder file in
     `crates/daw-ms20-lab/src/`);
   - what the archive's reviewers found (`docs/ms20/review-transcription.md`, `review.md`,
     `review-r169.md`, `verification.md`, `handoff.md`, `HANDOVER.md`), which findings were
     fixed and which remain open, with file and line;
   - your verdict: **carry over**, **carry over with these fixes**, or **transcribe again**,
     and why, in a sentence or two.

   Then a short list of the open transcription questions (for example R169 printed 43K against
   the manual's 0 to 5 V sustain figure; 18 keyboard shunts against 17 in the parts list) with
   the evidence on each side, and the device models with their provenance and what the
   reviewers said of each. Spot-check at least three values per block against the scan
   yourself, and say which.

The prose in the archive is dense and abbreviated ("R10515k/R103220" means "R105 15k, R103
220"). Read carefully; write plainly.

## Don't touch

`docs/decisions.md`, `docs/work/STATUS.md` (the lead's), the crates, `main`, any other branch,
any remote, `~/Code/ms20-reference` (read only), `~/.cache/daw-ms20-sources` (read only), other
repositories, the machine's settings, other users' processes. No push, no merge, no download.

## Done when

- `scripts/fetch-sources.sh` exits 0 with every hash matching, and exits non-zero on the
  altered scratch copy (show both runs' output in your report).
- `docs/circuit/sources.md`, `docs/circuit/sources/manifest.tsv`, `docs/circuit/manifest.md`
  and `docs/circuit/carryover.md` are committed.
- `docs/work/sources-audit-report.md`: at most 40 lines of plain prose: what was done, the
  evidence, what failed or stayed unclear, and the commits.

Commit as you go on your branch, `w/sources-audit`; nothing left uncommitted at the end.

## Stop rule

Three experiments in a row without an identified cause, two hours on one question, or anything
outside this task: stop, commit, and write the report with the question in it. This task needs
little CPU: no ngspice and no builds.
