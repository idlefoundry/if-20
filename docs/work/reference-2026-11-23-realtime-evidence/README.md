# Evidence: the real-time models on REFERENCE_2026_11_23

All from the Linux workstation, 2026-11-24, ngspice 47 through plugin-kit-spice's slots. The report is
`docs/work/reference-2026-11-23-realtime-report.md`. Every log has plugin-kit-circuit's operating-point notes
("an operating point accepted on ngspice's criterion") filtered out.

- `first-*.log`: the `ref23_*` tests' first runs against 2026-11-06's ceilings, and the probes.
  - `first-old-lp-probe.log`: 2026-11-06 read at LP OUT, from `old-lp-switch-probe.rs.txt` and
    `old-lp-sweep-probe.diff`.
  - `first-ref23-res-oldfractions.log`: 2026-11-23's resonance at 2026-11-06's fractions, from
    `res-oldfractions-probe.diff`.
- `vca-shunt-probe.txt` and `vca-shunt-probe.rs.txt`: the experiment that identified the cause of the low-pass
  shortfall.
- `final-figures.log`: `hi_rev1`, `hi_switch` and `eg2_events` with `--nocapture` on 536e02a. It holds every
  figure in the report's section 3 but the resonance tables.
- `final-hi-rev1-ac-cold.log`: `hi_rev1_ac` from a cold cache on 536e02a, with the resonance tables of both
  builds.
- `final-full-tests.log`: `-p ms20 -p ms20-circuit -p ms20-lab` on 7c0bec8.
- `final-ms20.log`: `-p ms20` on 536e02a.
- `cost/`: the paced timing runs (`timing.sh.txt`, `timing_b.sh.txt`), their CSVs and uptimes.
