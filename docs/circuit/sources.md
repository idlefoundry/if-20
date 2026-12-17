# Sources

The [manifest](sources/manifest.tsv) now pins 32 files, totalling 59,057,008 bytes
(59.1 MB, below the 500 MB limit), verified on the Linux workstation on 2026-11-07.
The initial 25 files totalled 43,389,282 bytes. On 2026-10-06 they were copied,
never moved, from `~/.cache/daw-ms20-sources` to `~/.cache/ms20-sources`, with
both hashes checked and no download. Later acquisitions were approved separately.
The two MC-family sheets added on 2026-11-05 are ON Semiconductor revision 11
from 2014, retrieved from public mirrors after the publisher returned HTTP 403.
They are manufacturer documents for the named family, not vintage-die authentication.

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
| P | `Korg_MS-20_Service_Manual-polynominal.pdf` | A third scan of the service manual (11 pages). Corrected 2026-11-07: it draws the Korg35 filters (IC9, IC10 KORG35 on page 4; KORG35 x 2 in its parts list), not the OTA revision; no cached source draws the KLM-307 board. |
| D | `2SK94-NEC.pdf` | The mirrored historical 2SK94 sheet constrains the Korg35 JFET family without identifying Korg’s selected rank. |
| D | `panasonic-NHG-A-20140502-ihs.pdf` | Panasonic’s modern capacitor sheet gives loss context without establishing original capacitor ESR. |
| D | `2SC1623.pdf` | NEC's 2SC1623 sheet supplies the Korg35 NPN's ratings, gain and capacitance; the owner downloaded it by hand (the site asks for a security code), so the script verifies but cannot fetch it. |
| D | `2SA812.pdf` | NEC's 2SA812 sheet supplies the Korg35 PNP's ratings, gain and capacitance; the owner downloaded it by hand (the site asks for a security code), so the script verifies but cannot fetch it. |
| T | `ngspice-source/ngspice-47.tar.gz` | ngspice 47's source, read only (never built or installed) to find how the transient analysis handles breakpoints and its minimum step (D53); approved by the owner on 2026-11-04. |
| D | `mc14007ub-onsemi.pdf` | ON Semiconductor MC14007UB/D July 2014, revision 11, manufacturer data for the MC family; public mirror, not proof of vintage Motorola die parameters. Owner approved 2026-11-05. |
| P | `KLM-307.GIF` | Korg's drawing of the later production's KLM-307 board: the LM13600 high-pass and low-pass and the 2SC945 pair VCA (FILTER TYPE REV 2, D93). Public mirror; owner approved 2026-11-07. |
| D | `lm13700.pdf` | TI LM13700 revision F, the LM13600's proxy; the sheet says only the buffers' input bias (independent of IABC in the LM13700) differs. Owner approved 2026-11-07. |
| D | `mc14069ub-onsemi.pdf` | ON Semiconductor MC14069UB/D August 2014, revision 11, manufacturer data for the MC family; public mirror, not proof of vintage Motorola die parameters. Owner approved 2026-11-05. |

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
