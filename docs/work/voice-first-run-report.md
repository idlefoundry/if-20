The builders, runner, audio conversion and tests were ported in `2c66ae6`.
The supply, assumed loads, external processor and phones are omitted; the output is the volume wiper.
R169 defaults to printed 43K; the archive's 4.3K hypothesis remains named.
The ideal rails are +15 V and -15 V, retaining R110 470 ohm and C25 220 uF.
The assumption for the lead's `assumptions.md` is that `raw` is an ideal +18 V source,
the archive's name for the drawing's +18 V rail.

The original failure at 21.0747 ns named `j.xsample.jf1`; isolation evidence is in `ee34482`.
The initial-condition trial exposed a forced external/internal op-amp state mismatch (`2e9c226`).
Commit `3728184` removes every voice `.ic` and starts from ngspice's free operating point.
The startup assumption is that ideal current kicks stand in for instrument noise and power-on.
`Istartup_mg` feeds `xmg.integration_sum`, the C22 100 nF integrator input.
`Istartup_vco1` and `Istartup_vco2` feed C2 and C11 at `timing_terminal`, before their 10 ohm ESRs.
Each supplies +10 uA after 10 us, with 1 us edges, a 10 us plateau and a 2 s period.
The key stays at 20 ms. The lead stopped the unbounded 5 ms and 0.2 ms runs at about 539 and 3000 CPU s.

The bounded prefixes and all sixteen omissions are committed in `e396598`, each limited to 120 CPU s.
The 2 us request failed at 0.345825 ns, using 0.378 CPU s and accepting 30 timepoints.
The 10 us request failed at 0.377960 ns, using 0.362 CPU s and accepting 21 timepoints.
Both say “Timestep too small”, naming `j.xsample.jf1`; the 50 us request names `j.xkeyboard.j23`.
That request failed at 8.898277 ns, using 1.715 CPU s and accepting 292 timepoints.
The minimum accepted steps were 24.4141, 30.5176 and 38.1470 fs, respectively.
Their times were 0.345752, 0.377930 and 3.322144 ns, all before kicks or the key press.
The fastest nodes were LP feedback/output, VCO 1 buffer/saw and HP feedback/output, respectively.
They moved together across coupling/feedback capacitors by about 17.0604, 13.2814 and 24.3058 uV.

Removing keyboard, noise, either VCO, mixer or sample-and-hold made the 2 us voice finish.
Eight omissions hit the CPU cap; accepted counts and reached times are unavailable, with no plot.
Removing MG or EG1 still failed. No unique causal block or pair is isolated by these outcomes.
The six suspects pass alone; corrected native-neighbour evidence is in `f21e81f`.
The VCO group with keyboard, pitch, noise and mixer took 61.361 CPU s for 2 us, accepting 40639 timepoints.
Its minimum was 0.1953125 ps at 136.982813 ns, led by VCO 1 buffer/saw changing 0.620202 uV together.
The sample-and-hold and unused default noise output share only ideal rails with the voice.
Fixture corrections (`94f4e96`) remove disconnected normal stubs; block definitions remain unchanged.
Both VCO removals clear failure, so the reviewers' Q5/Q8 gate-to-ground finding is a candidate.
The transcription instead connects `Jcascode` gates to `sum`; no fix was made.
Single-pole macros, assumed ESR, uncertified keyboard ladder and reported reset overcurrents remain defects.
Timing, loads, exact decks and internal-node traces are in `timing.md` and `voice-first-run/bounded-results.json`.
Formatting, workspace Clippy, five validation tests and the bounded unit test pass; the full ngspice suite was not rerun.
No longer run, WAV, pitch or sustained audio cost exists. Diagnosis stops here for the lead's remedy.
