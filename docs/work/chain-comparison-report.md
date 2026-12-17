The bounded task ends after four diagnostic cases; chain acceptance remains blocked.
The retained cache was audited read-only before any new transient. No library defect was demonstrated.
The isolated control starts at vco1_cv 4.191581144 V after dynamic gmin stepping;
the whole voice starts at -0.382198174 V after transient operating-point fallback.
Their written D28 key sources are identical. C6 reaches 4.194540853 and 4.194540667 V at 20 ms.
D28 settles the held key; it does not impose identical initial voltages or oscillator phases.
The replay holds its first centered interval mean back to zero, rather than replaying the key switch.
Both inputs match the retained Rust writer in all 29,999 nonterminal diagnostic cells exactly.

Protocol 11aa42a precedes every new transient. All four 0.3 s cases complete on the Linux workstation with ngspice 47.
They retain the same circuit, ring, mixer, downstream load, panel, trims, 100 kHz replay and 0.25 us offset.
Only the two selected input histories differ within a pair; source provenance is never relabeled.
D54 has no audio replay to separate here; its written-deck collision check is tested.
Every case records its computed initial states and unchanged start guard.
The 0.130014 to 0.185014 s window and every D40/D47 target stay unchanged.
L1 history-pair VCO errors are 28.914 and 681.795 ppm; both start guards fail.
L3 errors are 0.523 and 7.444 ppm, within 58 ppm; both start guards pass.
Native cycle RMS variation falls from 413 to 833 ppm at L1 to 6 to 14 ppm at L3.
All crossing times, individual cycle sequences and complete source histories are retained.
Harmonics pass, but aligned mixer residuals fail: -26.497 dB at L1 and -32.140 dB at L3 against -55 dB.
The same-core period result supports a material L1 numerical timing confound, not an electrical-cut pass.
Startup and steady input differences are still combined; the residual cause remains unresolved.
The old whole-L1 comparison remains failed. No full filter/output note or WAV was made.

The evidence index is docs/work/chain-comparison-evidence/result-index.json; interpretation.md gives limits.
Hashes, logs, tool, machine, CPU and wall counters are retained; four cases use 238.883114 s of child CPU.
New native files and complete CSV histories are at ~/.cache/ms20-chain-comparison-630a20b.
Next, gate the existing converter/alignment offline on a known identical periodic waveform at different phases.
Keep -55 dB, the current conversion, grids, window and alignment; record a failure before new native work.
If that passes, propose a bounded joined-versus-split control/oscillator L3 fixture with full drawn loads,
D28 and unchanged 58 ppm, 0.1 dB and -55 dB limits. The lead reviews before any further native run.
Fmt and all-target Clippy pass. Debug workspace tests pass: 168 tests, one existing ignore and three named exclusions.
All 13 example tests, nine comparison Python tests, the raw gate and three retained runner tests pass.
checks.json records exact commands, exclusions, logs, hashes and the missing-tool regression mutation.
The first workspace check session ended with signal 15; its partial evidence and cache were preserved.
The worker's user service completes verification; no diagnostic case is repeated.
Commits are 11aa42a for audit/protocol, 41eb4f5 for L1, 2c36499 for L3/results and 2c24dfb for verification recovery.
