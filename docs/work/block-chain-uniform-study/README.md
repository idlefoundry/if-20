# Uniform replay and local-cut continuation

The lead's 2026-10-07 instruction replaces the first study's dense native replay and
jittered whole-L1 comparison. `../block-chain-continuation.md` records that correction;
`../../circuit/block-chain.md` gives the groups, exact cut loads and current limitations.
Control replay starts at 100/200 kHz; audio starts at 1/2 MHz. Each pair holds
the other cut fixed, and a target miss refines that cut alone by one octave.
All evidence here was made on the Linux workstation with ngspice 47 at nice 19 and idle I/O priority,
through plugin-kit-spice's shared slots and timing lock. No part, device or trim changes.

Run `ms20-lab block-chain-uniform <phase> <absolute-output-directory>` with the phase
names documented in block-chain.md. Phase JSON preserves completed measurements and
partial failures. Named subdirectories preserve every simulator log and compact run
record. `experiments.json` is the stop ledger; inspecting one failed source cache in
several dependent phases counts as one experiment. An unchanged numerical failure is never rerun. The initial lab CPU cap was
removed after it terminated a replay; `execution-limit-correction.json` records
the cause and `*-cpu-limited.json` retains the old attempt. Identified execution
failures receive an inherited-limits identity with the same grid and solver. Dense `cache/`, raw plots and machine-specific wrappers remain ignored locally.
`source-index.json` maps the first filter driver's source entry to the separately
retained `archived-L3-oscillator-input` record and log. This keeps the old native
source distinct from the corrected control-to-oscillator replay source.
Run `python docs/work/block-chain-uniform-study/summarise.py` to regenerate the current
convergence tables from compact evidence without starting a simulation. The native
first study and two whole-voice studies remain below those tables as history.

The lead-terminated 8 MHz records and logs remain in the two
`lead-terminated-*-8-MHz` directories and `*-lead-terminated.json` checkpoints.
Revised receiving studies require the corrected control and proved oscillator source.
The prior 100/200, 200/400 and 400/800 kHz pairs missed only the old -60 dB residual
limit. Their D40-only stop ledger and results are archived as `*-d40-stopped.*`.
The lead identifies the floor as VCO reset-timing noise. Provisional D47 accepts
-55 dB only for VCO-containing outputs, pending the owner; other targets stay D40.
The 100/200 kHz pair passes and selects 100 kHz. A fresh stop ledger applies.
The actual mixer input-stage load passes locally under D47. The filter 1/2 MHz
pair is incomplete because both L3e runs collapse at high-pass Q4. The prescribed
filter ladder is retained independently; complete native traces without a complete
comparison baseline do not qualify settings. The default control prefix is complete.
Old 8 MHz grid labels and fixed-input placeholders belong to retained attempts,
identified by the earlier-checkpoint links and source-index.json.

The final WAVs, if receiving settings qualify, are `voice.wav` and `voice-listen.wav`.
The voltage file has one volt per sample unit, 96 kHz, 32-bit IEEE float, without gain
normalisation. The listening file removes DC and applies 5 ms endpoint fades. A
solver qualification or any unproved cut remains explicit in `note.json`.
Neither file can approve a reference by itself.

The fresh continuation stops after the 2 MHz filter run, L3h and L3q fail without
an identified cause. L1 and L3 complete but cannot qualify against the failed
L3e baseline. `stop-summary.json` records the exact three experiment identities,
diagnostic times and remaining gaps; `experiments.json` blocks further launches.
Output studies, VCA cuts and the chain note and both WAVs remain unrun. The local
mixer result and 100 kHz control grid remain passing provisional D47 results.
