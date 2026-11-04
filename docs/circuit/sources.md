# Sources

The [manifest](sources/manifest.tsv) pins 25 files, totalling 43,389,282 bytes
(43.4 MB, below the 500 MB limit). On 2026-10-06, on omarchy, every file was
copied, never moved, from `~/.cache/daw-ms20-sources` to `~/.cache/ms20-sources`.
The archive hash was checked before copying and the destination hash afterwards.
No file was downloaded. The archive and its cache were left unchanged.

The manifest follows the TR-808's `path`, `url`, `sha256`, `tag`, `notes` shape.
P means Korg's own document, including a mirror of its scan. D means a data sheet;
its tag does not authenticate a mirror's maker attribution or the original die.
T means a third-party reading or photograph. W means web or simulator context.

## Retained sources

| Tag | Private cache file | Use |
|---|---|---|
| P | `Korg_MS-20_Service_Manual.pdf` | Korg service manual supplies the selected early drawings, specifications, parts list and adjustments. |
| T | `MS20_study.pdf` | Tim Stinchcombe supplies a second reading of Korg35 topology and reverse operation, without authenticating MS-20 values. |
| W | `stinchcombe-korg.html` | The study author’s Korg page records the context and discovery links for the filter sources. |
| P | `KORG35.pdf` | Korg’s letter and Mori drawing supply Korg35 internals; the personal educational-use scan stays private. |
| D | `rc4558.pdf` | TI RC4558H data provide comparison bounds for a later amplifier proxy, not the original NEC die. |
| D | `tl081.pdf` | TI’s TL08xx sheet constrains classic TL081 and TL082 sections; H variants are excluded. |
| D | `cd4007ub.pdf` | TI’s sheet supplies MOS-array pin topology and proxy limits for MC14007. |
| D | `ca3140.pdf` | Renesas’s sheet supplies CA3140 pinout, limits and null-circuit evidence. |
| D | `2SC1583.pdf` | The historical dual NPN sheet supplies pinout, gain rank and matching limits. |
| D | `2SK30A.pdf` | Toshiba’s historical sheet supplies JFET ranks and capacitance evidence. |
| P | `KORG_MS-20_UserManual.pdf` | Korg’s original owner’s manual supplies control behavior, voltage conventions and documented patches. |
| D | `cd4011b.pdf` | TI’s sheet supplies four NAND gate pinouts and a logic proxy for the original NEC package. |
| D | `cd4069ub.pdf` | TI’s sheet supplies inverter pinouts and a behavior proxy for the original Motorola package. |
| P | `Korg_MS-20_Service_Manual-alt.pdf` | A second scan of the early drawing helps read EG2 and auxiliary noise values. |
| T | `ms20-wiring1.JPG` | A public instrument photograph provides wiring context; its production revision is unverified. |
| D | `lm339.pdf` | TI’s classic comparator sheet supplies proxy behavior without proving original NEC equivalence. |
| W | `ngspice-manual.pdf` | The official simulator manual supplies netlist syntax and seed documentation. |
| D | `lm340.pdf` | TI’s modern positive-regulator sheet supplies proxy limits for the separately checked supply. |
| D | `lm79.pdf` | TI’s modern negative-regulator sheet supplies proxy limits for the separately checked supply. |
| D | `2SC1685Q.pdf` | The historical 2SC1684 and 2SC1685 scan constrains reset and switching transistor ranks; its maker imprint is absent. |
| D | `2SA564-original.pdf` | The historical 2SA564 and 2SA564A scan constrains PNP ranks without resolving the drawing’s suffix conflict. |
| D | `upc4558.pdf` | NEC’s March 2004 uPC4558 family sheet constrains amplifier behavior without authenticating the original die. |
| P | `Korg_MS-20_Service_Manual-polynominal.pdf` | The later-production scan documents the OTA revision and supplies no early filter values. |
| D | `2SK94-NEC.pdf` | The mirrored historical 2SK94 sheet constrains the Korg35 JFET family without identifying Korg’s selected rank. |
| D | `2SC1623.pdf` | NEC's 2SC1623 sheet supplies the Korg35 NPN (Q1 to Q3); downloaded by the owner by hand on 2026-11-04. |
| D | `2SA812.pdf` | NEC's 2SA812 sheet supplies the Korg35 PNP (Q5); downloaded by the owner by hand on 2026-11-04. |
| D | `panasonic-NHG-A-20140502-ihs.pdf` | Panasonic’s modern capacitor sheet gives loss context without establishing original capacitor ESR. |

Korg35 PDF page 2 is Mori's letter dated 5 December 2000; page 3 is his circuit
drawing. Page 1 states an educational-use condition, and the letter restricts
use to personal interest and prohibits economic advantage. Under D5, keep the
scan and all crops in the private cache or scratch directory, never re-host them,
and describe the circuit in our own words. The lead revisits this before release.

The primary service manual fixes the early revision. The alternative early scan
is a legibility aid, not an independent bill of materials. The Polynominal scan
contains the later OTA drawing and is retained only to identify that revision.
The wiring photograph's production revision is unknown. The Stinchcombe study
contains MS-10 examples and a substituted JFET; those values are not MS-20 evidence.
The cached simulator manual is a development snapshot, not proof of an installed
ngspice build. None of these data sheets supplies permission to copy a vendor model.

## Cache verification and fetching

Run `MS20_SOURCES_OFFLINE=1 scripts/fetch-sources.sh` to check the real cache
without network access. Set `MS20_SOURCES` to name another cache. Without the
offline setting, the script fetches only missing files from their manifest URLs,
verifies temporary bytes before installing them, and checks every cached hash.
A mismatch is an error: it never replaces an existing file or downloads a repair.
A missing file in offline mode, a failed fetch, malformed input, an empty manifest,
or a missing required tool exits non-zero. Obtain the owner's approval through the
lead before each new download, including its name, URL, size and SHA-256.

## Sources deliberately left behind

Every omitted manifest or extra cache file is listed below. None was copied.

| Archive cache file | Reason |
|---|---|
| `MIT6_012F09_lec04.pdf` | Lecture notes supplied generic physics for experimental device models. |
| `MIT6_012F09_lec10.pdf` | Lecture notes supplied generic physics for experimental device models. |
| `MIT6_012F09_lec13.pdf` | Lecture notes supplied generic physics for experimental device models. |
| `capacitor-loss-discovery-v2-20261005-1.received` | An acquisition response was not adopted as a circuit source. |
| `capacitor-loss-discovery-v3-20261005-1.received` | An acquisition response was not adopted as a circuit source. |
| `capacitor-loss-discovery-v3-20261005-2.received` | An acquisition response was not adopted as a circuit source. |
| `cargo-config.html` | Cargo configuration evidence served tooling experiments, rather than the circuit. |
| `cargo-profiles.html` | Cargo configuration evidence served tooling experiments, rather than the circuit. |
| `ngspice-master-capask.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-capload.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-jfet2.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-jfet2.c.source.json` | Acquisition metadata is not a source document. |
| `ngspice-master-jfet2ask.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-jfet2ask.c.source.json` | Acquisition metadata is not a source document. |
| `ngspice-master-jfet2mpar.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-jfet2mpar.c.source.json` | Acquisition metadata is not a source document. |
| `ngspice-master-mos1.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-mos1ask.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-mos1defs.h` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-mos1load.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `ngspice-master-niinteg.c` | Upstream implementation text served simulator diagnostics, rather than the transcription. |
| `nichicon-uvr-source-20261005-1.received` | An acquisition response was not adopted as a circuit source. |
| `nichicon-uvr-source-20261005-2.received` | An acquisition response was not adopted as a circuit source. |
| `psfet.pdf` | The model-formulation paper served a simulator experiment, rather than an original device specification. |
| `psfet.pdf.source.json` | Acquisition metadata is not a source document. |
| `ti-tl081-product.html` | The product page only located the excluded vendor SPICE archive. |
| `tl081-sloj069.301` | The vendor SPICE archive or extracted model is outside the data-sheet modelling rule. |
| `tl081-sloj069.zip` | The vendor SPICE archive or extracted model is outside the data-sheet modelling rule. |
