# The owner’s manual's patches

The source is the cached `KORG_MS-20_UserManual.pdf`, SHA-256
`8e482ee1651b19d230c18c1d87c6b6441ff88af1f37eff89bae30b9e2d69b9de`.
Pages count from its cover, matching the scan's footer. English pages were read,
with the translated charts checked where they share the same panel drawing.
`ms20-lab manual-patches` emits the complete data from `patches::manual`.
Each of the fourteen entries has all 33 knobs, all selectors, the button,
a `Panel`, its cables and its manual page. Drawn settings remain separate from
the electrical fractions; changing the generic law need not reread the chart.

## What the manual documents

| Pages | Content | Treatment here |
|---|---|---|
| 8 | The controls and keyboard, without a sound setting. | The jack names and roles are read with pages 3 and 7. |
| 9 | Normal Setting, both saw waves at 8 feet. | The documented default is data. |
| 10 | Waveform and PW examples, without complete sound settings. | Both waveform selectors and PW are in the reference plan. |
| 11 | MG shapes at 0, 5 and 10; envelope behaviour; wheel and momentary-trigger uses. | MG shape is in the data and plan; the momentary trigger is planned through J31 to J27. |
| 12 | Delayed vibrato, modulation wheel, noise as audio, sample-and-hold input/clock examples. | Two MVCA patches and pink noise as audio are data. The S/H sound chart covers the sampled pink noise and MG clock. Alternative wheel, envelope and external clock inputs are left for later coverage. |
| 12 | SQ-10 sequencing, a second MS-10, and ESP connections. | External instruments and the audio-input stage are outside this voice's reference. |
| 14–29 | German and French versions of the preceding explanations. | These repeat the English material. |
| 30–39 | Ten complete sound-setting charts. | All ten are data, alongside Normal Setting. |
| 40–41 | Guitar Synthesizer I and II, with an external guitar and the ESP. | Inventoried, but excluded under D4 until an audio input joins the reference. |
| 42 | An appended handwritten Ocarina chart, with no attributable manual heading. | Excluded from the factory-manual set because its authorship is unknown. |

The setting charts were read at 150 dpi, as 1000 x 650 crops of the controls
and separate crops of the cable endpoints. The source images stay outside git.
A blank control adopts Normal Setting; the ESP's blank controls use chosen
middle positions and have no influence on these patches. Wheel arrows request
movement, so a static gate uses its centre unless a textual example explicitly
chooses another position. The UFO's rate sweep starts at 0; Horn/Brass's 3 to 4
cutoff uses 3.5. The other drawn endpoints and numbers are retained literally.
MASTER TUNE 0 and VCO2 PITCH 0 are the centres of their bipolar scales.
The signed PITCH annotations, including the third chart's +3rd, use +3 on
that dial in these data; the resulting musical interval is not a calibration
claim. The Organ text asks for +5 while its drawing says +3, and the S/H text
mentions EG1/EXT while the cable drawing ends at VCO1+2 CV IN. Both data entries
retain the drawing and record the disagreement.

## Proposed assumption A28, for the lead to number

The A-taper letter states no curve. For the manual's mechanical positions only,
use the generic two-decade law `f(x) = (10^(2 x) - 1) / 99`, with `x = number / 10`.
It gives exactly 0 and 1 at the ends and 0.090909 at 5. This is an assumption,
not a measured Korg taper. B controls use `number / 10`; the two bipolar dials
use `(number + 5) / 10`. The typed parts still accept electrical fractions and
are unchanged. Revisit the generic law with original pot or unit measurements.

All fourteen entries depend on A28 because their chosen volume is at the
middle of an A track: Normal Setting, Synthe Bass, Hammond Organ, Parallel
thirds and fifths, Voice, Pitch Bend, Steam locomotive, UFO, Horn/Brass, Violin,
S/H sound, Delayed vibrato, Modulation wheel, and Pink noise through EXT SIGNAL IN.
Other A controls, including VCO1 LEVEL and the modulation depths and envelope
times, use the same stated law. Numeric knobs from the charts are `Number`;
ranges and pointers retain their description and selected position; unmarked
knobs and the textual examples' chosen values remain distinguishable.
`manual_patch_data_preserve_drawn_numbers_ranges_cables_and_generic_audio_law`
checks completeness, conversion, restored settings, source-specific endpoints,
range retention and rejection of invalid settings.

## The bounded joining gates

Each patch was attempted once for 25 ms on the Linux workstation, through plugin-kit-spice,
with a 120 CPU-second process bound. The unchanged provisional settings are
ngspice 47, Gear order 2, default tolerances and a 2 us maximum step. D28 holds
the previous key through 20 ms, releasing it from 20.000 to 20.010 ms; the
new key is after this short gate. No signal fixtures, kicks, .ic or UIC are used.
Connected noise uses A25's existing seed, 19800120.

| Data id | Manual page | Cables, jack designators | Result | Analysis CPU seconds | Smallest saved step, seconds |
|---|---|---|---|---|---|
| normal | 9 | None | 25 ms complete | 6.95922 | 2.315537033e-10 |
| synth-bass | 30 | J28 to J26 | 25 ms complete | 3.87724 | 1.024745040e-08 |
| organ | 31 | J33 to J26 | 25 ms complete | 12.65810 | 1.243585096e-10 |
| parallel-thirds | 32 | None | 25 ms complete | 7.29477 | 2.367028362e-10 |
| voice | 33 | J28 to J26 | 25 ms complete | 4.09021 | 1.716350149e-08 |
| pitch-bend | 34 | J28 to J24 | 25 ms complete | 4.95969 | 3.559296920e-10 |
| steam | 35 | J7 to J27; J28 to J14 | 25 ms complete | 10.29750 | 4.525773593e-10 |
| ufo | 36 | None | 25 ms complete | 3.99189 | 3.018899958e-09 |
| horn | 37 | None | 25 ms complete | 6.54896 | 1.288995178e-10 |
| violin | 38 | None | 25 ms complete | 7.46458 | 1.889748878e-10 |
| sample-hold | 39 | J19 to J2; J7 to J5; J8 to J26 | 25 ms complete | 22.96290 | 1.069893722e-10 |
| delayed-vibrato | 12 | J3 to J10; J16 to J4 | 25 ms complete | 6.01120 | 4.069781595e-10 |
| wheel-vibrato | 12 | J3 to J10; J16 to J4; J28 to J15 | 25 ms complete | 5.35953 | 4.606818746e-10 |
| pink-audio | 12 | J19 to J13 | 25 ms complete | 11.08380 | 2.261840194e-10 |

The fourteen runs used 113.55959 analysis CPU seconds in total. Exact decks,
logs and complete settings are in `docs/work/patches-gates/`; native rawfiles
remain local and ignored. `retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs`
checks the retained settings, deck hashes and measured coverage. The executable
test `every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start`
runs or revalidates all fourteen gates; REQUIRE_NGSPICE makes a missing tool fatal.
`patch_gate_rejects_nan_short_missing_auxiliary_and_missing_tools` checks the
invalid-input guards, including the MVCA's saved output.

The native cache is under this worktree's `target/patch-runs`, or
`MS20_PATCH_CACHE` when explicitly set. Entries are addressed by the machine,
ngspice version and input deck hash, with an exclusive lock per entry. Every
read checks the current settings and deck, diagnostic log, complete finite
native vectors, measured statistics and recorded file hashes. Completed native
runs can be imported only after the same validation. Failed or incomplete
entries are rejected. A fresh simulation still requires the Linux workstation's load below
24 and the existing kit's slots. The test
`cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool`
enforces rejection of a changed deck, warning, truncated rawfile, NaN, changed
measurement and missing tool. This follows the brief's requirement to cache
ngspice results without accepting stale or damaged evidence.

These are convergence gates, not settled reference notes. C6 is about 4.19454 V
at 20 ms in thirteen patches. The UFO, with PORTAMENTO 10, is still at
-0.251427 V: its previous-note storage has not settled at the fixed 20 ms hold.
Before any full reference, the chosen solver and D41 calibration must land,
and the held voltage, both envelopes' release and both VCOs' steady swing must
be checked per patch. A wheel patched into the VCO CV input and centred at 0 V
also need not give a keyboard-pitched oscillating note; convergence alone does
not assert that it does. No failed patch was retried or solver option changed.
