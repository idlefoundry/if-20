# The unpatched voice as a chain of blocks

D45 authorizes this study after the whole voice failed to converge. The lab builds every
group from the unchanged typed sections, device cards and factory trims. It runs ngspice 47
through plugin-kit-spice, under its four machine-wide slots and shared timing lock. All
results in this study are made on omarchy, at nice 19 and idle I/O priority. No stray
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

The bounded L1 smoke command is `ms20-lab block-chain-l1 <output-directory>`; the planned
validation and group ladder command is `ms20-lab block-chain-study <output-directory>`.
The cache retains dense decks and raw plots locally; compact run records, logs and WAVs
are retained in `docs/work/block-chain-study`. Each process has a 1200 CPU-second bound.
The study's choices and comparison results are recorded there as they complete.
