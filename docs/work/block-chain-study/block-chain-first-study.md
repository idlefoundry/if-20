# The unpatched voice as a chain of blocks

D45 authorizes this study after the whole voice failed to converge. The lab builds every
group from the unchanged typed sections, device cards and factory trims. It runs ngspice 47
through plugin-kit-spice, under its four machine-wide slots and shared timing lock. All
results in this study are made on the Linux workstation, at nice 19 and idle I/O priority. No stray
capacitance, initial condition or unconditional oscillator kick is added.

The control group contains the keyboard, total modulation, modulation generator, EG1,
EG1's KLM-128 distribution and its permanently connected modulation VCA, and EG2. The
oscillator group contains both VCOs, the ring modulator, waveform selectors and mixer.
The filter group contains both filters, including R108 and R109 and their shared
R110 and C25 supply branch. The output group contains the VCA and volume network, with
KLM-128 R42 and R47, each 4.7 kohm, loading the output as D17 specifies.

The chain follows control, oscillators, filters, output. Control also drives the filter
and output groups directly. Every downstream cut is an ideal voltage source with one
inline PWL pair at every accepted upstream time point, written with round-trip numeric
precision. No knot is dropped and no audio-rate resampling is used as a drive. Each
upstream run includes the following load. The approximations are subject to the L1
comparison; an op-amp's finite open-loop output resistance does not disappear from the
upstream simulation.

| Cut net | Upstream source impedance | Downstream network retained upstream | Reason and omitted active load |
| --- | --- | --- | --- |
| `vco1_cv` | Keyboard IC5 follower, with its 60 ohm open-loop output resistance, through R46 100 ohm and J26 0.1 ohm. | Both native 100 kohm range ladders and selected range contacts, including VCO2's J24 0.1 ohm normal. Each logarithmic amplifier's summing node is at ideal virtual ground. | The follower drives large resistances. The logarithmic amplifiers' finite input offset and bias are omitted from the load equivalent. Their complete native cards remain downstream. |
| `exp_control` | IC4.b's output through R40 5.11 kohm, shunted by R38 100 ohm: passive Thevenin resistance 98.08 ohm. | The drawn passive network is already in total modulation; the downstream connection is directly to Q6.a and Q7.a bases, with no passive input resistor. | The two matched-pair base loads are omitted upstream, not silently replaced by a resistor. This is an approximation requiring the native-period comparison. |
| `to_vcf` | IC6.b follower, with 75 ohm open-loop output resistance and feedback. | Both filter modulation pots, R79 and R131, and their complete passive noninverting cutoff sums, including R96 and R95, cutoff and trim pot bias feeds. | The downstream op-amp noninverting inputs have high impedance. Their bias currents and input capacitance are omitted upstream. The pitch modulation pot remains native in control. |
| `eg2_vcf` | IC20.b's feedback output through R161 1 kohm. | J14 and J21 normals, both envelope-depth pots, R78 and R130, and the same complete passive cutoff sums. | The drawn input resistors and pot loads remain. The cutoff amplifiers' high-impedance input cards are omitted upstream. |
| `eg2_vca` | IC21 follower, with 75 ohm open-loop output resistance and feedback. | VCA R125 100 kohm in series with R122 1 Mohm to ground. | Q19's base branch through R124 1 Mohm is active and omitted upstream. The follower sees a very light load; its cost must be measured. |
| `mixed` | IC8.a feedback output, with 75 ohm open-loop output resistance. | High-pass R100 20 kohm and R104 47 ohm, a 20.047 kohm passive DC load. | C15 1 nF couples the attenuator to an active filter terminal. Its extra current is omitted upstream. R104 limits the passive attenuator's impedance to at most 47 ohm, small against R100; that bound alone is not an accuracy proof. |
| `lp_out` | IC11.a feedback output through C32 33 uF, with native peak feedback and VR22 10 kohm retained. | VCA R123 6.2 kohm and R121 220 ohm, a 6.42 kohm passive load. | Q19 also draws collector current; that active load is omitted upstream. This cut is after a coupling capacitor, not an ideal buffered output, and must be judged by the audio comparison. |

These are passive-network cuts, not a claim of exact bidirectional equivalence. All
active downstream devices remain native in the receiving group. A cut that misses D40
must be reported before these results are used as a reference.

The cache key includes the exact group netlist hash and exact replay hash, ngspice
version, machine, solver and duration. Reads require the executable to exist, an exact
executable-deck hash, the complete D31 log, finite full-duration native vectors, the
requested maximum step, ideal rails and valid accepted/rejected counters. The named tests
in `crates/ms20-lab/tests/block_chain.rs` exercise native replay, reciprocal grouping,
D40 targets, invalid inputs and cache corruption, with ngspice required here.

The bounded L1 study-note command is `ms20-lab block-chain-l1 <output-directory>`;
validation and the group ladders use `block-chain-study`. A group can be run separately
with `block-chain-group-study <control|oscillators|filters|output>`, whole L1 runs with
`block-chain-whole-l1`, and completed prefixes reanalysed without simulations with
`block-chain-analyse`. Each command takes the output directory last. The generic chain
API takes explicit settings for all four groups and a full-duration note setup.
The cache retains dense decks and raw plots locally; compact run records and logs are
in `docs/work/block-chain-study`. Each process has a 1200 CPU-second bound. An unchanged
failed deck is retained as a failure, rather than rerun when the chain is inspected.

## Results and available settings, 2026-10-07

The [current convergence tables](convergence.md) report the complete measurements.
Control timing chooses L1, reltol 1e-3, trtol 7 and maximum step 2 us, for reference and
preview. The largest envelope error against the 0.25 us baseline is 0.022767 percent;
its own 1 us proof gives 0.012401 percent, both below 0.1 percent, and start guards pass.
This is an envelope timing choice, not a proof of modulation-generator phase or DC bias.

Oscillators choose L3, reltol 1e-4, trtol 1 and maximum step 2 us, for preview only.
Their period errors are 23.508 and 25.372 ppm and largest harmonic error 0.000729 dB,
but the -56.591 dB residual misses the -60 dB reference target. No independent candidate
passes every reference target, so no oscillator reference or half-step proof is selected.
The L3e baseline cannot choose itself, and L5 and L6 are informational.

The default L1 chain stops in the filter group at 251.535 ms. Single-VCO L1 and L3
also stop there, naming high-pass or low-pass JFETs. No cause has been identified.
The three-experiment stop rule was enacted. The driver had advanced to the next
scheduled pair before the worker observed the third failure: L3q also collapsed at
70.3806 ms and L3h was cancelled. L3e, L5 and L6 were not started. Filters have no
baseline, reference or preview. Output has no complete native filter drive and no
ladder results. The 2 ms chain test completes all groups, but proves no held note.

Both whole L1 runs complete. Available chain-prefix VCO period differences exceed
58 ppm: 359.106 and 1063.709 ppm for default, 348.835 and 178.147 ppm for single VCO.
Both whole and chain L1 oscillator start guards fail; these differences mix reset jitter
with loading cost. Envelope time errors are at most 0.047223 percent and fit D40.
The single-VCO oscillator-stage mixer diagnostic has 0.076125 dB largest harmonic error
and -20.035274 dB residual. Final-output harmonics and residual are unavailable.

One cut has an identified loading limitation. The omitted Q6.a and Q7.a base currents
shift `exp_control` by 5.341 uV against the whole voice at 130.014 ms. Its 98.08 ohm
source resistance implies 54.5 nA of omitted current. The default CV and range currents,
divided by BF 570, independently estimate 55.2 nA:
`(4.1921 V / (2 * 100 kohm) + 4.1921 V / (4 * 100 kohm)) / 570`.
The shift corresponds to about
208 ppm of exponential current at 25 C, already larger than D40's 58 ppm budget.
A derived linear base-current load is a proposal for the lead, not a proved correction.
The keyboard pitch cut differs by only 1.916 uV. The free-running MG phase differs;
its default depth is zero, and modulated settings remain unvalidated.

`REFERENCE_OPTIONS` records control's timing setting only. `PREVIEW_OPTIONS` records
control and oscillator settings only; the filter and output entries remain absent.
`CUTS_VALIDATED` remains false. The existing whole-voice note command still refuses
unproved settings. No selected-settings chain note command is supplied, and the normal
0.5 s held note with a 1 s release tail was not run. No WAV was written: a partial filter
trace is not an output note. All remaining gaps are recorded in the worker report.
