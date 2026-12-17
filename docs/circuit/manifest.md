# The revision modelled

Decision D3 selects the Korg MS-20's early circuit: KLM-127 OLD PRODUCTION,
with two Korg35 filters, KLM-128 and KLM-129. This is a coherent set of drawings,
not an identified physical unit. The scans establish neither a serial number
nor a manufacturing date. The [source manifest](sources/manifest.tsv) pins their
identities; the primary service manual is `Korg_MS-20_Service_Manual.pdf`,
SHA-256 `4f6487d0faabe0e1bb3715e81150f63486d84be6aabd8406a8102e6466242fdb`.

PDF pages below count from one, including the cover. Printed pages are the
numbers on the drawings, one less than the primary PDF page. Component numbers
restart on each board; a board name is necessary when citing a part.

## Drawing for every block

| Block | Drawing | PDF page | Printed page |
|---|---|---:|---:|
| Keyboard pitch voltage, trigger and portamento. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| VCO1 and its pulse and triangle shaping. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| VCO2 and its comparator. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| The ring modulator. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| Waveform selectors and mixer. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| The high-pass filter and its controls. | KLM-127 OLD PRODUCTION, IC9. | 4 | 3 |
| The low-pass filter and its controls. | KLM-127 OLD PRODUCTION, IC10. | 4 | 3 |
| Korg35 internal circuit and component identities. | Mori's KORG35 circuit drawing in `KORG35.pdf`. | 3 | None. |
| Main VCA and signal output. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| EG1 and EG2. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| The modulation generator. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| Total modulation and common pitch modulation. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| The control wheel and momentary switch. | KLM-128. | 6 | 5 |
| Noise and sample-and-hold. | KLM-128. | 6 | 5 |
| The optical modulation VCA and EG1 distribution. | KLM-128. | 6 | 5 |
| The external signal processor. | KLM-129. | 6 | 5 |
| The power supply, checked separately from the voice. | KLM-127 OLD PRODUCTION. | 4 | 3 |
| Patch-panel jacks, normals and test points. | The block diagram, read with both circuit pages. | 12, 4, 6 | 11, 3, 5 |
| The headphone input load at SIGNAL OUT. | KLM-128's headphone amplifier. | 6 | 5 |

The voice uses ideal +15 V and -15 V rails under D4. The power supply and
external signal processor are transcribed and checked as separate blocks.
The headphone amplifier is outside the voice's scope; the lead must state how
its connected input load is represented at the main output. The archive includes
both amplifier inputs there, so omitting that load would change the reference.

## Supporting pages and the title check

On 2026-10-06, on the Linux workstation, the hashed private PDFs were rendered with `pdftoppm`
into `/tmp/ms20-sources-audit-2bir0w17`. The service pages were rendered at
150 dpi; readable crops were at most 1000 by 800 pixels. Small locators were used
for headings and position, not for uncertain component values. These headings
were read directly, including the absence of a new heading on the continuation.

| PDF page | Printed page | Heading or board label read from the scan | Use |
|---:|---:|---|---|
| 2 | 1 | `1. SPECIFICATIONS`. | This gives control ranges and signal conventions. |
| 3 | 2 | `2. STRUCTURAL DIAGRAM`. | The left column continues the specifications, including SIGNAL OUT's impedance. |
| 4 | 3 | `3. CIRCUIT DIAGRAM`, `KLM-127(OLD PRODUCTION)`. | This is the selected main circuit. |
| 5 | 4 | `KLM-127(NEW PRODUCTION)`. | This identifies the excluded later main circuit. |
| 6 | 5 | `KLM-128` above and `KLM-129` below. | These are the selected auxiliary and external signal processor circuits. |
| 7 | 6 | `KLM-307`, with the IC legend naming 13600. | This identifies the excluded later filter and VCA board. |
| 8 | 7 | `4. FRONT VIEW OF PRINTED CIRCUIT BOARD`, `KLM-127(OLD PRODUCTION)`. | This supports component placement on the selected main board. |
| 9 | 8 | `KLM-127(NEW PRODUCTION)`. | This is later-production placement context. |
| 10 | 9 | `KLM-128C` and `KORG KLM-307`. | These are placement drawings; the C suffix is printed here, not on the selected KLM-128 schematic. |
| 11 | 10 | `5. PARTS LIST`, with mechanical parts excluded. | This cross-checks values and aggregate counts. |
| 12 | 11 | `6. BLOCK DIAGRAM`. | This cross-checks normals and test-point numbering. |
| 13 | 12 | `7. ADJUSTMENT PROCEDURE`, sections 7-1 through 7-3. | These cover power ripple, oscillator pitch and keyboard voltage. |
| 14 | 13 | The continuation begins `7-4 VCF Fc adjustment`. | This sets each filter's self-oscillation to 500 Hz. |

Korg35 PDF page 2 carries Korg's letter, Yasuhiko Mori's name and the date
5 December 2000. Page 3 is headed KORG35 Circuit Diagram and credits Mori.
Its scan and derived views stay private under D5.

## The production change

The later KLM-127 NEW PRODUCTION drawing on PDF page 5 does not contain the
old main board's Korg35 filter and Q19 output networks. Its mixer output and
control connections lead to the separate KLM-307 drawing on PDF page 7, which
uses LM13600 chips for the filters and places its VCA and output there. The board
placement pages confirm the two arrangements. This task does not establish a
serial-number boundary or a date for that change.

Only the OLD PRODUCTION circuit and Mori's Korg35 internals supply early voice
values. The alternative early scan can clarify the same drawing. The Polynominal
scan is later-production evidence only. The Stinchcombe study's MS-10 examples,
substitute JFET, LM13700 implementations, MS-20 mini and other reissues do not
supply missing values. The unresolved readings and carryover conditions are in
[carryover.md](carryover.md); this revision map does not certify the models,
calibration, convergence or a reference recording.
