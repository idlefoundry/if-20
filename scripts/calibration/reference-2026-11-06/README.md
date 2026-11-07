# Scripts for the hardware reference's session of 2026-11-06

See `docs/calibration/reference-2026-11-06.md`. In order:

1. `analyze_reference.py SESSION OUT`: the measurements, from the capture project (numpy, scipy; run on
   the Mac, where they are installed: omarchy has neither, and no packages are added there).
2. `run_ac.sh` and `run_ac2.sh` (omarchy): one AC sweep of the drawn filters through
   `cargo run -p ms20-lab --example filter_ac` and `scripts/ngspice.sh`, into `/tmp/k2ac/runs*/`;
   `run_ac2.sh` also sets R91 and R129 in the printed deck. Each run's deck, log and CSV are kept.
3. Beside `out/` and the fetched sweeps (`spice/`, `spice2/`, `spice3/`, `spice4/`, the lab share's
   `circuit-sweeps/runs`, `runs2`, `runs3`, `runs4`): `compare_filters.py out/filters.json spice
   out/filters_vs_circuit.json`; `fit_trims.py`; `fit_peaks.py`; `fit_peaks2.py` and `fit_peaks3.py`
   (they reuse `fit_peaks.py`'s helpers); `compare_final.py`.

These are one night's working scripts, kept so the numbers can be reproduced; a lasting calibration
tool belongs in the lab (`calibrate.rs`) once the owner has decided the adaptation.
