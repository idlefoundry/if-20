# Evidence for `reference-2026-11-23-vca-report.md`

Every file was made on the Linux workstation on 2026-11-24 (ngspice 47 through plugin-kit-spice's slots; timing under the
exclusive timing lock).

| File | What |
|---|---|
| `inherited-first-run.log` | The previous worker's first run of the `ref23` tests on its uncommitted work (12:00 to 12:07), kept as found |
| `ref23-ngspice.log` | The `ref23` tests of `hi_rev1`, `hi_rev1_ac` and `hi_switch` on 797e17c's ceilings (12:33 to 12:40) |
| `q3-off-probe.txt` | LP 5 PEAK 10's first harmonic with the VCA control at 5 V and 0 V on both builds; the prewarp frequencies; each VCA's gain across frequency |
| `sweep-start.txt`, `ana.py`, `ana2.py` | HI's and 4x's error over the cutoff sweep's first windows on both builds, from the test's `MS20_HI_DUMP` |
| `checksum.log`, `checksum.sh.txt` | `rev1_checksum` on this branch (1aface4) on each calibration and unset, and on bef4c9b extracted by `git archive` |
| `vco1-c4-pw-half.log` | The VCO 1 C-4 case at PW 0.5 on 2026-11-23, its first run (open ceilings) |
| `cost/` | `bench_filter_hi2.sh` at HI (`hi`) and four times (`4`) on each calibration: CSVs, `uptime` and stderr (`.load`), and the script that ran them |
| `full-checks.log` | The final fmt, clippy and debug test run of `ms20`, `ms20-circuit` and `ms20-lab` |
| `vco-expo-rerun.log` | `vco_expo` rerun warm after the full run's cache race |
