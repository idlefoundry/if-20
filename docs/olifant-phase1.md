# IF-20 circuits for Olifant, Phase 1

[Olifant issue 1](https://github.com/idlefoundry/olifant/issues/1) covers this work.
The reference engines are IF-20 main at `035709653590ccabeccd6e5945c1c8dcb94a507e`
and Olifant main at `5d217f7a2df085d1053e7b1f70d138ccb4344a8d`.

## Circuit boundary

Use [`ms20::standalone`](../crates/ms20/src/standalone.rs), a public module in the
existing circuit engine crate. It owns the oscillator interface and exposes the
existing loaded filter paths through a common sample interface. Its normal
dependency graph is `ms20-circuit`, `plugin-kit-circuit` and their support
crates. A caller can use it without a plug-in host, editor or SPICE runner.
A new workspace crate could enforce a smaller DSP package boundary. Today that
would require moving shared calibration, device and solver code or wrapping
`ms20` from another crate with the same dependency graph.

IF-20's HI `PitchPath` and the standalone `Vco` share the core and shaper
preparation and the sample step. The voice still supplies its cached converter
logarithms, its original master-to-slave reset fractions and its previous-sample
FM value. It still sets mixer loads and selects and steps the ring in its own
render loop. The HI voice calls `FilterPath::tick` on the same revision path
after its existing control updates, with its existing mixers, drive, VCA, and
output processing. The trait dispatch is static for each concrete revision.

## Oscillators

| Circuit | Signal options and modulation |
| --- | --- |
| VCO 1 | Saw, triangle and variable pulse from `VcoOutputs`. Its original noise position belongs to the voice's noise generator. `Shapers::set_pw` accepts an electrical width setting from 0 to 1 and updates live without allocating. |
| VCO 2 | Saw or pulse from `VcoOutputs`. The pulse shaper selects the fixed pulse or square using `set_vco2_square`. The ring position uses the square comparator and the separate `Ring` circuit. The shared output struct's triangle field has the shaper's NaN sentinel for VCO 2. |
| Ring | Configure both shapers with the thresholds from `Ring::thresholds`, initialize with their comparator voltages using `Ring::start`, and pass their per-sample crossings to `Ring::step`. This models comparator logic, timing, levels and load. It needs events from both oscillators. |

Prepare `Vco::new(kind, panel, calibration, host_rate, initial_current)` off
the audio thread. The VCO returns shaper voltages from `tick(current_amps,
sync_fractions)` at host rate. Its band-limited audio and the ring have 32 host
samples of delay. `core().segment()` gives the reset fractions on the undelayed
sample grid. Pass a sorted list of fractions to sync. Olifant's `Cross::sync`
carries one fraction per frame or `NO_CYCLE`. The adapter can pass zero or one
event and should publish the first reset in a sample if multiple are possible.
Validate the pitch/frequency ceiling against that policy and the core's event
capacity before enabling SYNC in the slot.

IF-20's physical keyboard uses Hz/V, range-dependent exponent tables and a
shared converter bus. For a free Olifant slot, propose
`Hz = 440 * 2^((MIDI - 69)/12)`, then invert the selected `CoreMap::period(i)`
against `1/Hz` on its qualified monotone current range. That includes reset
time and the original VCO-specific load. Prepare a log-frequency to
log-current table off-thread with explicit endpoint clamps. Apply range as an
octave transposition and VCO 2 interval as a pitch offset before lookup. Measure
interpolation error and operating limits at the supported rates. A caller that
supplies original converter currents can continue to use the physical law.

Apply Olifant FM to the requested log pitch before lookup. IF-20's K-2 MK II
mode uses the previous sample of VCO 1's saw in volts, scaled by 0.35 octaves/V
and clamped to ±3 octaves before the current multiply. Olifant's FM buffer is a
gain-scaled common signal, so the Olifant FM depth needs a volts-to-common-level
decision. Ring needs the partner's comparator events or a dedicated paired
module. `Cross::source` offers the partner's audio, which lacks those events.

Proposed `Vco::start_at(phase, current)` would map the phase to the steady
cycle, including the reset event, and initialize the ramp, BLEP delay and
waveshaper histories coherently. Free phase keeps the circuit state running.
Record latency-aligned restart and master/slave tests before advertising
`Can::phase`, `lock` or `together`. Use measured waveform correlation for
`Can::alike` once waveform levels and start phase are settled.

## Filters

Prepare `Rev1Filter::on` or `Rev2Filter::on` with the matching build from
`Calibration::with_filters`, the electrical `Panel`, `FilterControls`,
the host rate and `FilterRate`. The inputs are mixer volts. `FilterTap`
selects HP OUT, LP OUT or SIGNAL OUT. HP OUT and LP OUT are **loaded** probes of
the original circuit. LP OUT receives the high-pass signal and SIGNAL OUT
includes the VCA. `FilterTap` is the existing `Read` enum with an added
`HpOut` variant. Rust callers with an exhaustive match on `Read` need to
handle the new tap. REV 1 is the Korg35 6 dB/octave HP and 12 dB/octave
Sallen–Key LP. Both pull current from the negative rail held by C25 through
R110. REV 2 uses the LM13600 OTA KLM-307 path. Its LP and VCA are solved in one
Newton block. The default REV 1 build also couples its LP to the KLM-307 VCA
in one block. The loaded probes preserve these dependencies.

A combined filter slot can take the loaded LP OUT tap and pass it to
Olifant's separate amp. To expose independent `Hp` and `Lp` types, reuse
the circuit stages in IF-20, give each its own state and nominal source and
load, and give each REV 1 stage its own rail state with the omitted stage's
nominal current. Qualify the LP's nominal VCA load and operating bias before
splitting out either fused LP/VCA block. Compare these stage boundaries with
matched ngspice loads and document the difference from the coupled voice.
Phase 1's bit-null claim covers the original topology and loaded taps.

**Cutoff and peak.** Olifant supplies MIDI pitch for each cutoff sample, with
tracking and modulation already applied. Map it to frequency with the same
MIDI law as pitch, then invert the circuit's nominal pole or pole-pair law
against its bias/control value. Use the REV 1 operating-point linearization
and REV 2 natural-frequency model to qualify the maps by revision, stage and
PEAK. PEAK remains the circuit's own pot position, with its board's electrical
taper. `Calibration::panel` is the mark-to-electrical conversion for IF-20
and is setup work. The existing REV 1 summed FC voltage and REV 2 OTA
exponential bias stay in the solver. Determine a single monotone nominal
frequency convention per stage before using Olifant's `cutoff::Law`
(the current implementation inverts frequency against bias current).
Calibrate that convention separately from the resonant peak or a −3 dB point.
Prepare maps at setup and evaluate bounded interpolation on the audio thread.
The 20 kHz prewarp ceiling is already part of each HI model's numerics.

**Rate and latency.** The paths support fixed 2×, 4× and 8×. IF-20 REV 1 HI
switches 2×/4× around the predicted HP pole pair, with hysteresis and a hold.
Its extra ring delay already equalizes the input and output group delays
across this switch. REV 2 HI is fixed 2×. For the first Olifant real adapter,
propose a fixed factor per quality and setup, subject to the resonance and
CPU checks. Audio latency is the up-plus-down delay expressed in host
samples. The fixed-rate control delay is the upsampler delay to the solver,
plus any net shift introduced by the cutoff-control update scheme. Use
Olifant's delay staging to align bypass, parallel slots, sync, and automation.
The relevant integration checks live in `tests/all/delays.rs`.

**Levels and drive.** The API uses circuit volts with standing bias. For
Olifant, measure each oscillator into its nominal mixer load. Remove standing
voltage with a coupling stage and use the saw's AC RMS times √3 as the
common 1.0 peak reference, retaining each waveform's relative level. Define
filter 1.0 input with that same nominal mixer stimulus and apply the
Olifant `drive` multiplier before the electrical input. DC-block or center
the output according to the chosen stage boundary and normalize against a
measured passband reference. Leave absolute gain, coupling corner and cutoff
maps for Phase 2. IF-20's own drive staging and output level matching remain
in its voice.

## Startup and dependency pinning

Run preparation off the audio thread. IF-20's embedded
`ref_2026_11_23.bin` is installed via `install_precomputed`; it is tied to
the exact 2026-11-23 calibration. It accelerates the process-wide tables,
including the core maps and converter tables. Prepare rate-specific state
and the shapers before rendering even when tables are installed. For
Olifant, propose a version-matched asset owned by IF-20 and exposed via the
circuit crate or an optional data feature, so a production adapter can warm
it once without depending on `if20-plugin`. The Phase 1 circuits compile
without plugin assets, and parity tests use the existing asset to keep
startup deterministic. A cold table build is setup work and its time varies
with the machine.

Olifant's Phase 1 stub uses a Git revision on IF-20's
`olifant/if20-phase1` for the integration check. For production under
Olifant R1, merge the extraction into IF-20 main and then pin that exact main
commit from Olifant. All circuit implementation stays in IF-20.

At the baseline, IF-20 main pins `plugin-kit-circuit` at `f3973bea`,
SPICE and analysis at `15e79be`, and its plug-in framework/stereo at
`729103a`. Olifant pins its direct framework/stereo stack at `bc57597b`.
The standalone crate's runtime uses the IF-20 circuit pin and has no
framework type at its interface. Keep those pins for the parity check. If
shared circuit types or duplicate sources become material, qualify a common
plugin-kit main commit in a separate migration and run both instruments'
goldens. Land any shared solver or resampler fixes in plugin-kit first.
Phase 1 requires no changes to plugin-kit or the house playbook.

## Verification

`cargo test -p ms20 --test standalone` uses fixed MIDI notes, pulse widths
and a live PW change, free/synced and FM cases, saw/triangle/pulse/square
outputs and the ring. It compares the standalone oscillator with separately
prepared pre-extraction HI primitives. The loaded-filter test compares each
tap with the native HI engines and an independent instance of the existing
2× up/down recipe at three cutoff/PEAK settings per revision. Both use
44.1, 48 and 96 kHz and require finite, identical `f64` sample bits.

At complete-voice scale, save the five `hi_bench` captures from
`0357096`, then check the new build with the same host and toolchain and
compare the saved files byte for byte. That checks the cached converter
path, both filter revisions, and the existing sync/FM, sweep, drive, and
patch routing through the actual HI voice. Keep the raw captures outside
the repository. On Legion, all five 24,000-sample captures matched byte
for byte and had zero solver caps. The standalone renders also passed
at all three rates. These parity checks qualify extraction, with circuit
accuracy still covered by the separate ngspice suites.

## Questions for Nolan

1. Which revision ships first, REV 1 Korg35 or REV 2 KLM-307? REV 1 offers
   the recognizable Korg35 character.
2. Should Olifant start with one combined HP→LP slot or two independently
   patchable slots? A combined slot preserves the original interaction.
3. Should ring be a paired oscillator module, or should Olifant extend
   its cross-oscillator contract to carry comparator events?
4. What should global LO select for IF-20 slots? Candidate plans are to
   extract the existing IF-20 LO stages after level/latency qualification
   or map LO to the initial qualified circuit mode until then.
5. Should IF-20 merge the Phase 1 extraction first, then have Olifant pin the
   merge commit from main as R1 specifies?
