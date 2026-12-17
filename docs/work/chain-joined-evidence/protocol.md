# Matched joined and split fixture protocol

This protocol starts at c03281d on the Linux workstation. The lead has accepted the offline
converter/alignment witness without a measurement change. D58 remains failed.
The permitted cases, in order, are joined-L3, control-L3 and split-L3, each one
continuous 0.3 s transient at the existing L3 (Gear order 2, reltol 1e-4,
trtol 1, maximum step 2 us). No retry, new rung, grid or phase adjustment is allowed.
The native readiness gate follows each case before the next is launched.
A collapse, invalid/unstable measure or comparison miss stops native work.

Use the current SingleVco fixture, D55 Trims::FACTORY, key 24, key-on
0.070014 s, hold 0.12 s, and D28's exact held-key source from the voice builder.
Both VCOs, ring and mixer remain native; only mixer_two is zero. No kick,
initial voltage, UIC or forced phase is permitted. Save complete control and
oscillator outputs, ramp and buffer/reset states in both receiving cases.

Joined-L3 contains the complete six control and four oscillator sections from
the current group builders. Remove only the isolated control's pitch-load
substitute, replacing it with those complete native oscillator sections.
Retain all other control loads and the oscillator group's downstream load.
Control-L3 uses the unmodified control group builder, including its pitch-load
substitute. Split-L3 uses the unmodified oscillator group builder and receives
only vco1_cv and exp_control from control-L3 through the existing centered
100 kHz replay with 0.25 us offset. The join is the sole intended circuit cut.

The omitted downstream sections are bounded by the current drawn input networks:
HP R96/VR20/R91/VR7/R76/VR17/R78/VR18/R79/J14.normal and
LP R95/VR21/R129/VR8/R128/VR24/R130/VR23/R131/J21.normal load to_vcf
and eg2_vcf; VCA R125/R122 load eg2_vca; HP R100/R104 load mixed.
These are the complete input loads as represented by the current group builders,
not filter/output internals. The split control's VCO range ladders terminate in
virtual grounds; its exponential load is the existing beta-derived current law.
Inventory tests must prove all native sections and every retained load against
those builders, with no duplicated pitch parts in the joined deck.
The fixture cannot validate omitted filter/output feedback or their cut loads.

Before native work, audit retained fixture/deck hashes read-only for an identical
L3 source. Prior L3 oscillators use L1 control histories; prior long control is
L1. Neither is a matched L3 control source. Reuse only a complete identical deck
with validated inputs. New decks/raw files stay in ~/.cache/ms20-chain-joined;
retain executable and source hashes, ngspice identity, machine, CPU and wall time.
Record actual operating-point paths and all saved initial native states.

Keep the measurement window 0.130014 to 0.185014 s. Existing Rust measurements
supply both native ramp periods, ten mixer harmonics and aligned mixer residual;
native generator timing uses the actual 0.070014/0.190014 s key events.
Both oscillator guards and the control guards must pass. D40/D47 stay 58 ppm,
0.1 dB, 0.1 percent and -55 dB. Preserve every native cycle, alignment scale and
offset, unaligned residual, complete input provenance and per-node timings.
Any missing, NaN, short or unstable measure fails. Analyze only completed vectors
after a miss; do not infer loading or jitter as a cause by elimination.

There are no audio replays here, so D54 has no control/audio intersection.
No WAV, full note, additional experiment or waveform export is permitted.
After a pass, specify exactly which pitch cuts this fixture covers and leave
full-note length, remaining cuts and main-output acceptance for the lead.
The brief's three-case and two-hour failure limits remain binding.
