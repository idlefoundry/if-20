# D59 causal comparison, declared before any new transient

The retained cache is read-only. `compare.py audit` checks the complete decks,
logs and all native columns against the retained hashes before preparing cases.
It retains complete native control histories outside git, initial states, the
operating-point paths and every cycle in the original steady window.

The audit distinguishes two DC solutions under the identical D28 held-key
schedule. The whole voice uses transient operating-point fallback and the
isolated control uses dynamic gmin stepping. A first-cell interval mean drives
the oscillator replay, rather than the key switch itself. No shared initial
capacitor voltage is specified by D28. No demonstrated defect warrants changing
the lab, the physical circuit, or the source construction.

Exactly four new oscillator transient cases are permitted, in this order:

| Case | Native control source, unchanged provenance | Existing solver |
| --- | --- | --- |
| control-L1 | Retained l1-control, isolated control group | L1 |
| whole-L1 | Retained whole-L1, whole_voice true and group Output | L1 |
| control-L3 | Retained l1-control, isolated control group | L3 |
| whole-L3 | Retained whole-L1, whole_voice true and group Output | L3 |

The selection is explicitly vco1_cv and exp_control; no whole-voice artifact is
relabeled as a control-group artifact. Every source retains its original fixture,
deck, raw and log hashes, native duration and machine. The stopped filter is unused.
All cases use the retained single-VCO oscillator circuit, ring, mixer, drawn
downstream input load, calibrated trims and panel. Only the named replay values
change within a pair. Both use the existing centered native integration at
100 kHz, offset by 0.25 us, for one continuous 0.3 s diagnostic fixture.
The retained complete oscillator decks run 1.570014 s; the retained L3 deck also
has mixer_two at 1. They are not identical executable cases and are not rerun.

The input-history factor includes the entire startup and steady microvolt
differences, rather than selecting a post-start constant or aligning phase.
L1 versus the already-qualified L3 tests the known D41 reset-timing floor; it is
not a new convergence rung or a response to a failed transient. Record every
initial native state, operating-point path and unchanged ten-cycle start guard.
No UIC, initial-condition assertion, kick, phase forcing or time shift is allowed.
There is no audio replay in these cases; D54 separation is therefore inapplicable.
The written-deck separation validator must reject collisions wherever audio and
control replays do meet, and its regression test exercises that condition.

The measurement window stays 0.130014 to 0.185014 s. Retain all crossing times and
cycle periods, their RMS and maximum variability and adjacent-period changes.
Use the existing Rust measurements for both VCO periods, ten mixer harmonics
and aligned residual. Targets remain 58 ppm, 0.1 dB and D47's -55 dB; the start
guard remains 0.1 percent. Mixer measures are diagnostic, not main-output proof.

A smaller L3 history effect would bound the combined input-history effect on
these isolated cores. Reduced L3 variability would support the known L1 timing
floor. Neither establishes a statistical noise distribution, isolates a pure
startup effect, or proves an electrical cut correct. A whole-L1 mismatch can
remain confounded by the whole solver's numerical history. A miss is retained,
never relabeled a pass. Stop at any collapse, three unexplained experiments,
two hours on one failure, or a need for any fifth case. No WAV is exported.

The next acceptance proposal must retain the failed all-L1 result, D40 and D47,
and specify a comparison capable of separating numerical history from electrical
loading before any full filter/output note is resumed by the lead.
