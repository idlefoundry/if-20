# Brief: the REV 1 filters' HI mode at twice the rate

Written 2026-11-08 by the lead, for the worker who built `ms20::hi::rev1`. Read D109 to D113.

1. **Quality as data:** the filter path takes a quality setting, as the CA-72's modes do: the
   four-times model (the higher quality, every guarded figure as now) and HI at twice the rate
   with the trapezoidal rule and the period-back start. The default for HI is twice.
2. **HI's distances from ngspice,** measured on the same benches as the four-times model's (the
   harmonics at the takes' drives, resonance at CUTOFF marks 0 to 10 and PEAK 0, 7, 10,
   self-oscillation, the VCA's law, the sweep), each recorded in `docs/realtime/fidelity.md` with
   its own test and a ceiling a little above its figure; the four-times tests unchanged.
3. **Its cost,** paced under the exclusive lock with the load recorded: default, LP 7 PEAK 7, and
   the costliest settings, with the worst block under 34 % of the period.
4. **A listening comparison** on the local-network listening page: ngspice, the four-times model and HI side by
   side at LP 7 PEAK 7, the EG2 sweep, and a self-oscillating mark (6 or 8), labelled honestly with
   each one's measured distance; verified from another local-network machine.

Branch: `git fetch origin && git switch -c w/rt-filter-hi-mode origin/w/realtime` in your
checkout; the rules as before (nice 19, `ionice -c3`, `CARGO_BUILD_JOBS=4`, the lock for timing,
no push or merge, the lead's files untouched, no audio device, `TMPDIR` on your own scratch if
`/tmp` is short). Done when the mode, its guarded figures, its cost and the listening page are
committed and fmt, clippy and the workspace tests pass (load-gated refusals said). Report in
`docs/work/rt-filter-hi-mode-report.md`, at most 30 lines. Do not end your turn while a run you
need is still going.
