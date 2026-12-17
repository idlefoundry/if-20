The owner approved downloading the two named MC-family manufacturer sheets.
Both PDFs are cached privately on the Linux workstation and pinned in the source manifest.
MC14007UB/D is July 2014 revision 11, seven pages and 118755 bytes.
MC14069UB/D is August 2014 revision 11, six pages and 112525 bytes.
The publisher is ON Semiconductor; neither sheet authenticates a vintage Motorola die.
The original publisher URLs return HTTP 403. Mouser returned non-PDF responses.
Public copies came from Farnell and ChipDip; rejected responses were not cached.
Canonical/retrieval URLs, revisions, sizes and full SHA-256 hashes are retained
in motorola-source-sheets-evidence/acquisition.json and manifest.tsv.
Both pinned hashes reproduce through curl; Farnell requires a browser user agent.
The fetcher now sends Mozilla/5.0. Six named offline tests enforce fetching,
hash rejection, corrupt-cache retention, offline behaviour and missing-tool failure.
The full offline cache check verifies 30 files totalling 57108176 bytes.
PDF metadata reports unencrypted documents without JavaScript. Both title pages
and pages 2 to 4 were rendered and inspected; all text was extracted privately.
MC14007UB page 2 supplies the transistor/substrate topology; page 3 gives
Cin 5 pF typical and 7.5 pF maximum. Page 4 gives inverter switching/load formulas
and typical source/sink curves. Page 1 warns that two outputs lack ESD protection;
the exact protection topology must be resolved before changing TI-derived pad clamps.
MC14069UB page 2 gives topology and switching test conditions. Page 3 gives Cin
5 pF typical, 7.5 pF maximum and rise/fall/propagation figures with 50 pF load.
These add useful qualification anchors, differing from the current TI-proxy
Cin target. Neither independently specifies IC22 pins 5/9 junction capacitance
or a body-effect model. A switching intercept is not an isolated pad capacitor.
No physical value, card, trim, solver, simulator or acceptance target changed.
No SPICE experiment or new audio was produced. PDFs and renders stay out of git.
